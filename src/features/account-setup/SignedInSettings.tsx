import { type FormEvent, useEffect, useState } from "react";

import { LONGEST_SENDER_NAME } from "@/entities/account";
import { useTranslation } from "@/shared/i18n";
import {
  getAccountSettings,
  isCommandError,
  nameAccount,
} from "@/shared/ipc/client";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import type { MailAccountSummaryDto } from "@/shared/ipc/generated/MailAccountSummaryDto";
import { typedDirection } from "@/shared/ui/direction";
import { Button } from "@/shared/ui/primitives/button";
import { Input } from "@/shared/ui/primitives/input";

import { Field } from "./Field";
import { RemoveAccount } from "./RemoveAccount";
import { SignInFailure, SigningIn } from "./SigningIn";
import type { SignInState } from "./useSignIn";

/**
 * The screen of an account that signs in through the browser: its address, the name it is shown by
 * here and the name its mail is signed with, and the way to remove it -- and, once its provider
 * stops letting this application in, the way to sign it in again.
 *
 * The names are the one thing typed, and saving them leaves the screen where it is: a name is
 * changed and looked at, not a step on the way somewhere. The address is the account itself and its servers
 * are its provider's, so neither is offered for changing. Signing in again is offered only on the
 * screen opened for it -- the access lapsed, or was taken back -- since signing in an account that
 * works changes nothing. It brings the same account back, as the same address or not at all.
 */
export function SignedInSettings({
  accountId,
  address,
  signIn,
  offersSignIn,
  onSignIn,
  onStop,
  onSaved,
  onRemoved,
  secretsInAFile,
}: {
  accountId: string;
  /** The address as the window's list of accounts holds it, and the one a removal asks for. */
  address?: string;
  signIn: SignInState;
  /** Whether the screen was opened to sign the account in again, the one time it offers to. */
  offersSignIn: boolean;
  onSignIn: () => void;
  onStop: () => void;
  /** The account as kept once its names are saved. The screen stays. */
  onSaved: (account: MailAccountSummaryDto) => void;
  onRemoved?: (accountId: string) => void;
  /** Where a refusal about the secrets has to say they are. */
  secretsInAFile: boolean;
}) {
  const t = useTranslation();
  /** The names as they are kept, `null` until they are read: nothing is saved over names not yet seen. */
  const [kept, setKept] = useState<{ shown: string; sending: string } | null>(
    null,
  );
  const [name, setName] = useState("");
  const [senderName, setSenderName] = useState("");
  const [saving, setSaving] = useState(false);
  /** Why the name was not saved: a code from the core, or the bridge not answering at all. */
  const [failure, setFailure] = useState<CommandError | "bridge" | null>(
    null,
  );
  const signingIn = signIn.status === "signingIn";
  const busy = signingIn || saving;
  const known = address !== undefined && address.trim() !== "";
  /** Nothing typed that is not kept already, so nothing for Save to do. */
  const unchanged =
    kept !== null &&
    name.trim() === kept.shown &&
    senderName.trim() === kept.sending;

  useEffect(() => {
    let active = true;
    getAccountSettings(accountId)
      .then((settings) => {
        if (!active) return;
        setKept({ shown: settings.displayName, sending: settings.senderName });
        setName(settings.displayName);
        setSenderName(settings.senderName);
      })
      .catch(() => {
        // Left unread, and so not offered for saving: the account still signs in and is removed
        // from here.
      });
    return () => {
      active = false;
    };
  }, [accountId]);

  const save = (event: FormEvent) => {
    event.preventDefault();
    if (busy || kept === null || unchanged) return;
    setSaving(true);
    setFailure(null);

    nameAccount(accountId, name.trim(), senderName.trim())
      .then((account) => {
        setSaving(false);
        // What is kept now, so Save greys out until a name changes again: the sign that they were
        // saved, on a screen that stays.
        const sending = account.senderName ?? "";
        setKept({ shown: account.displayName, sending });
        setName(account.displayName);
        setSenderName(sending);
        onSaved(account);
      })
      .catch((reason: unknown) => {
        setSaving(false);
        setFailure(isCommandError(reason) ? reason : "bridge");
      });
  };

  return (
    <form
      className="pane-column my-auto flex w-full flex-col gap-6 py-8 [--column:36rem] [--gutter:2rem]"
      onSubmit={save}
      aria-labelledby="account-signed-in-title"
    >
      <header className="flex flex-col gap-2">
        <h1
          id="account-signed-in-title"
          className="text-xl font-semibold tracking-tight"
        >
          {t("account.settingsTitle")}
        </h1>
      </header>

      <fieldset className="flex flex-col gap-4" disabled={busy}>
        <legend className="sr-only">{t("account.identity")}</legend>

        {known && (
          <Field id="account-email" label={t("account.email")}>
            {/* Read, not typed: filled grey, as a field that takes no typing is, so it reads
                neither as one waiting for a change nor as an empty one with an example in it. */}
            <Input
              id="account-email"
              dir="ltr"
              readOnly
              className="bg-muted dark:bg-muted"
              value={address}
            />
          </Field>
        )}

        <Field
          id="account-display-name"
          label={t("account.displayName")}
          hint={t("account.displayNameHint")}
        >
          {/* Left empty, the mailbox is shown by its address, and the field shows it there. */}
          <Input
            id="account-display-name"
            dir={typedDirection(name)}
            aria-describedby="account-display-name-hint"
            placeholder={address?.trim()}
            disabled={kept === null}
            value={name}
            onChange={(event) => {
              setName(event.target.value);
              setFailure(null);
            }}
          />
        </Field>

        <Field
          id="account-sender-name"
          label={t("account.senderName")}
          hint={t("account.senderNameHint")}
        >
          <Input
            id="account-sender-name"
            dir={typedDirection(senderName)}
            aria-describedby="account-sender-name-hint"
            autoComplete="name"
            maxLength={LONGEST_SENDER_NAME}
            disabled={kept === null}
            value={senderName}
            onChange={(event) => {
              setSenderName(event.target.value);
              setFailure(null);
            }}
          />
        </Field>
      </fieldset>

      <div className="flex flex-col gap-2">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
          <Button type="submit" disabled={busy || kept === null || unchanged}>
            {saving ? t("account.saving") : t("account.save")}
          </Button>
          {offersSignIn && (
            <Button
              type="button"
              variant="outline"
              disabled={busy}
              onClick={onSignIn}
            >
              {t("account.signInAgain")}
            </Button>
          )}
          {signingIn && (
            <Button type="button" variant="outline" onClick={onStop}>
              {t("account.signingInAgainStop")}
            </Button>
          )}
        </div>
        {/* Under the buttons: what the sign-in is doing, or why it or the saving failed. Its line
            is held while there is none of them, so nothing on the screen moves when one comes. */}
        <div className="min-h-5">
          <SigningIn waiting="account.signingInAgain" shown={signingIn} />
          {signIn.status === "failed" && (
            <SignInFailure
              failure={signIn.failure}
              failed="account.couldNotSignInAgain"
              secretsInAFile={secretsInAFile}
              // A sign-in as somebody else is refused by naming who it had to be.
              values={{ email: address ?? "" }}
            />
          )}
          {failure !== null && (
            <SignInFailure
              failure={failure}
              failed="account.couldNotSave"
              secretsInAFile={secretsInAFile}
            />
          )}
        </div>
      </div>

      {/* Only with its address, because the question asks for that address to be typed back, and
          with none known an empty field would match it before anything was typed. */}
      {known && (
        <div className="border-t border-border pt-6">
          <RemoveAccount
            accountId={accountId}
            email={address}
            disabled={busy}
            onRemoved={onRemoved}
            secretsInAFile={secretsInAFile}
            t={t}
          />
        </div>
      )}
    </form>
  );
}
