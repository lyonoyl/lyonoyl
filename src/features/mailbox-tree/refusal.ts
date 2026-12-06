import { throughTheBrowser } from "@/entities/account";
import { describeError, type TranslationKey, type Translator } from "@/shared/i18n";
import { isCommandError } from "@/shared/ipc/client";
import type { ErrorCode } from "@/shared/ipc/generated/ErrorCode";
import type { SignInDto } from "@/shared/ipc/generated/SignInDto";

/** What a folder's panel does with a change that did not happen. */
export type Refusal = {
  /** What the panel says, in the words for that refusal. */
  words: string;
  /**
   * The words on the way through, where it is signing the account in again: a password the server
   * would not take or this device no longer has, typed again, or a sign-in through the browser
   * that lapsed or is gone, made again. The panel offers it, as the sidebar does for a failed read;
   * `null` where there is nothing of the kind to do.
   */
  reconnect: TranslationKey | null;
  /**
   * Whether the sidebar was behind the server: a folder gone or replaced there, a name taken
   * there, folders inside one that this device has not read, a change the server may have made
   * after all, messages still on their way out — or a refusal that gives no reason, which is how a
   * server without codes answers for a folder gone or a name taken on another device. The folders
   * are read again and the account is read at once, so the sidebar shows what the server holds
   * rather than what was refused.
   */
  refresh: boolean;
};

const BEHIND_THE_SERVER: ReadonlySet<ErrorCode> = new Set<ErrorCode>([
  "folderNotThere",
  "folderNameTaken",
  "folderHoldsFolders",
  "folderChangeNotConfirmed",
  "folderChangeRefused",
  "messagesStillLeaving",
]);

/**
 * What a folder's panel says and does when a change to a folder did not happen: a name taken, the
 * server saying no, a server out of reach, a password it would not take. A failure of the bridge
 * itself has no code, and is said as one inside the app. `email` is the account's address, which
 * a refused password names, and `signsIn` how the account signs in, which decides what signing it
 * in again is called.
 */
export function refusalOf(
  reason: unknown,
  email: string,
  signsIn: SignInDto,
  t: Translator,
): Refusal {
  if (!isCommandError(reason)) {
    return {
      words: describeError({ code: "internal", message: "", path: null }, t),
      reconnect: null,
      refresh: false,
    };
  }
  if (reason.code === "unauthorized" || reason.code === "credentialsMissing") {
    return {
      words: throughTheBrowser(signsIn)
        ? t("folder.signInLapsed", { email })
        : reason.code === "unauthorized"
          ? t("folder.passwordRefused", { email })
          : t("folder.noPassword", { email }),
      reconnect: throughTheBrowser(signsIn)
        ? "folder.reconnectSignIn"
        : "folder.reconnect",
      refresh: false,
    };
  }
  return {
    words: describeError(reason, t),
    reconnect: null,
    refresh: BEHIND_THE_SERVER.has(reason.code),
  };
}
