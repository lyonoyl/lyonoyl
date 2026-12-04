import { describeError, type Translator } from "@/shared/i18n";
import { isCommandError } from "@/shared/ipc/client";
import type { ErrorCode } from "@/shared/ipc/generated/ErrorCode";

/** What a folder's panel does with a change that did not happen. */
export type Refusal = {
  /** What the panel says, in the words for that refusal. */
  words: string;
  /**
   * Whether the way through is the account's password typed again: one the server would not take,
   * or one this device no longer has. The panel offers it, as the sidebar does for a failed read.
   */
  reconnect: boolean;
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
 * a refused password names.
 */
export function refusalOf(
  reason: unknown,
  email: string,
  t: Translator,
): Refusal {
  if (!isCommandError(reason)) {
    return {
      words: describeError({ code: "internal", message: "", path: null }, t),
      reconnect: false,
      refresh: false,
    };
  }
  if (reason.code === "unauthorized") {
    return {
      words: t("folder.passwordRefused", { email }),
      reconnect: true,
      refresh: false,
    };
  }
  if (reason.code === "credentialsMissing") {
    return {
      words: t("folder.noPassword", { email }),
      reconnect: true,
      refresh: false,
    };
  }
  return {
    words: describeError(reason, t),
    reconnect: false,
    refresh: BEHIND_THE_SERVER.has(reason.code),
  };
}
