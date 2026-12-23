import { useI18n, type Translator } from "@/shared/i18n";
import type { NotUpdatingDto } from "@/shared/ipc/generated/NotUpdatingDto";
import { Panel } from "@/shared/ui/Panel";
import { Button } from "@/shared/ui/primitives/button";
import { howLongAgo } from "./howLongAgo";

/**
 * Which mailboxes are not updating, why, and the one thing that helps each, opened from the line at
 * the foot of the window, which has room to name one mailbox and only counts several.
 *
 * Each is named by its address, as the sidebar's line about a failed refresh names one, since a
 * display name tells nothing where two mailboxes share it, and said in what the person can do
 * about it: sign in again where the sign-in is what stopped it, try again where the server could
 * not be reached or the reading failed, and nothing where no pass has finished for a while without
 * failing, since reading the mailbox again would wait behind the pass still holding it, or for its
 * turn.
 *
 * The list is the one the line held when it was pressed, and it stays as it was while the panel is
 * up: a mailbox updating again would take its entry away, and the one below would move under the
 * pointer, its button where the button of another mailbox was a moment before.
 */
export function NotUpdating({
  accounts,
  onTryAgain,
  onSignInAgain,
  onClose,
}: {
  accounts: NotUpdatingDto[];
  /** Reads the mailbox again, as a press of refresh would. */
  onTryAgain: (accountId: string) => void;
  /** Opens the mailbox's screen to sign it in again. */
  onSignInAgain: (accountId: string) => void;
  onClose: () => void;
}) {
  const { t, language } = useI18n();

  return (
    <Panel
      title={t("activity.failingTitle")}
      onCancel={onClose}
      onSubmit={onClose}
    >
      <ul className="flex flex-col gap-4">
        {accounts.map((account) => (
          <li
            key={account.accountId}
            className="flex flex-col items-start gap-1 text-sm"
          >
            {/* The person's own address, which runs the way its own letters do and breaks
                anywhere rather than past the panel's edge. */}
            <span
              dir="auto"
              data-selectable=""
              className="max-w-full font-medium break-words [overflow-wrap:anywhere]"
            >
              {account.email}
            </span>
            <span className="text-muted-foreground">{why(account, t)}</span>
            <span className="text-muted-foreground">
              {account.lastSuccessAt === null
                ? t("activity.failingNever")
                : t("activity.failingLast", {
                    when: howLongAgo(account.lastSuccessAt, language),
                  })}
            </span>
            {account.why === "signIn" ? (
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="mt-1"
                onClick={() => onSignInAgain(account.accountId)}
              >
                {account.signsIn === "google"
                  ? t("activity.failingSignInAgain")
                  : t("activity.failingPassword")}
              </Button>
            ) : (
              account.why !== null && (
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  className="mt-1"
                  onClick={() => onTryAgain(account.accountId)}
                >
                  {t("activity.failingTryAgain")}
                </Button>
              )
            )}
          </li>
        ))}
      </ul>
      <div className="flex">
        <Button type="submit" variant="ghost">
          {t("activity.failingClose")}
        </Button>
      </div>
    </Panel>
  );
}

/**
 * Why one mailbox is not updating, in the words of what happened to it rather than of what the
 * core met: four reasons a pass wrote down, and a fifth for a mailbox no pass has finished for in a
 * while with none of them written. That one names no cause, since the core cannot tell a server
 * slow to answer from a turn not come yet or a first reading still going.
 */
function why(account: NotUpdatingDto, t: Translator): string {
  switch (account.why) {
    case "offline":
      return t("activity.failingOffline");
    case "signIn":
      return t("activity.failingSignIn");
    case "storage":
      return t("activity.failingStorage");
    case "other":
      return t("activity.failingOther");
    case null:
      return t("activity.failingLate");
  }
}
