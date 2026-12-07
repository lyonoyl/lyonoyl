import { CircleX, Loader2 } from "lucide-react";

import {
  describeError,
  useTranslation,
  type TranslationKey,
  type TranslationValues,
} from "@/shared/i18n";
import type { CommandError } from "@/shared/ipc/generated/CommandError";

/**
 * Under a sign-in's buttons while the browser is out: that the sign-in is waiting there.
 *
 * Something has to be moving. The page is in another window, often in front of this one, and a
 * button that went grey with nothing beside it reads as a press that did nothing. The way to stop
 * waiting is a button of the screen's own, beside the one that started it: nothing else ends the
 * wait, and a person who closed the browser's page is otherwise left looking at a screen that waits
 * for good.
 *
 * There, and empty, between sign-ins: a screen reader is told what a status says only when it
 * changes, and one put on the screen already saying it is not heard.
 */
export function SigningIn({
  waiting,
  shown,
}: {
  waiting: TranslationKey;
  shown: boolean;
}) {
  const t = useTranslation();

  return (
    <p
      role="status"
      className="flex items-center gap-2 text-sm text-muted-foreground"
    >
      {shown && (
        <>
          <Loader2
            aria-hidden="true"
            className="size-4 shrink-0 animate-spin motion-reduce:animate-none"
          />
          {t(waiting)}
        </>
      )}
    </p>
  );
}

/**
 * Why a sign-in failed, or the saving of what a screen holds, said in one line with a mark beside
 * it and announced, so a screen reader does not miss it.
 */
export function SignInFailure({
  failure,
  failed,
  secretsInAFile,
  values,
}: {
  failure: CommandError | "bridge";
  /** The line saying it failed, over the reason. */
  failed: TranslationKey;
  /** Where a refusal about the secrets has to say they are. */
  secretsInAFile: boolean;
  /** What the reason may name, such as the address that was expected. */
  values?: TranslationValues;
}) {
  const t = useTranslation();

  return (
    <div role="alert" className="flex items-start gap-2 text-sm">
      <CircleX
        aria-hidden="true"
        className="mt-0.5 size-4 shrink-0 text-destructive"
      />
      <span className="flex flex-col">
        <span className="text-destructive">{t(failed)}</span>
        <span className="text-xs text-muted-foreground">
          {failure === "bridge"
            ? t("error.bridgeUnavailable")
            : describeError(failure, t, secretsInAFile, values)}
        </span>
      </span>
    </div>
  );
}
