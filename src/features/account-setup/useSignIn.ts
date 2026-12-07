import { useEffect, useRef, useState } from "react";

import type { ThroughTheBrowser } from "@/entities/account";
import {
  addSignedInAccount,
  isCommandError,
  signInAgain,
  stopSigningIn,
} from "@/shared/ipc/client";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import type { MailAccountSummaryDto } from "@/shared/ipc/generated/MailAccountSummaryDto";

/** Where a sign-in through the browser stands. */
export type SignInState =
  | { status: "idle" }
  | { status: "signingIn" }
  /** Why the last one failed: a code from the core, or the bridge not answering at all. */
  | { status: "failed"; failure: CommandError | "bridge" };

/**
 * A sign-in through the person's browser, from the press to the account it brought.
 *
 * `words` is what the browser is left showing once it is back, in the person's language: the core
 * writes none of its own.
 *
 * A sign-in that was stopped is no failure. The person stopped it -- by Cancel, or by leaving the
 * screen -- and a refusal said back to them would be news of what they just did. Stopped, the screen
 * is as it was at once, without waiting for the core to answer: the browser may never come back,
 * and a stop that arrives after it did is too late to keep the account out, which then arrives as
 * any other does.
 */
export function useSignIn(
  words: string,
  onSignedIn: (account: MailAccountSummaryDto) => void,
) {
  const [state, setState] = useState<SignInState>({ status: "idle" });
  /** The sign-in the screen is waiting on. An answer to an earlier one changes nothing on it. */
  const current = useRef(0);
  /** Whether one is underway, for the screen going away to stop it. */
  const underway = useRef(false);

  // A screen taken away while the browser is open -- for another account's screen, say -- would
  // leave the core waiting on a page nobody is going to finish, holding the one sign-in it runs at
  // a time.
  useEffect(
    () => () => {
      if (underway.current) void stopSigningIn().catch(() => {});
    },
    [],
  );

  const run = (signingIn: () => Promise<MailAccountSummaryDto>) => {
    const mine = ++current.current;
    underway.current = true;
    setState({ status: "signingIn" });

    signingIn().then(
      (account) => {
        if (mine === current.current) {
          underway.current = false;
          setState({ status: "idle" });
        }
        onSignedIn(account);
      },
      (reason: unknown) => {
        if (mine !== current.current) return;
        underway.current = false;
        setState(
          isCommandError(reason) && reason.code === "cancelled"
            ? { status: "idle" }
            : {
                status: "failed",
                failure: isCommandError(reason) ? reason : "bridge",
              },
        );
      },
    );
  };

  return {
    state,
    /** Adds the account a person signs in to on the page of `way`. */
    add: (way: ThroughTheBrowser) =>
      run(() => addSignedInAccount(way, words)),
    /** Signs an account already here in again. */
    again: (accountId: string) => run(() => signInAgain(accountId, words)),
    /** Stops waiting on the browser. */
    stop: () => {
      if (!underway.current) return;
      current.current += 1;
      underway.current = false;
      setState({ status: "idle" });
      void stopSigningIn().catch(() => {});
    },
  };
}
