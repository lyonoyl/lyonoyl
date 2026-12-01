import { useEffect, useRef } from "react";

import { useTranslation } from "@/shared/i18n";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/shared/ui/primitives/alert-dialog";

/**
 * The question asked before messages in the trash are thrown away for good: how many, and that
 * nothing brings them back.
 *
 * Asked from every way of throwing them away — the buttons, the row's menu, the menu bar and the
 * key — because the trash is where the way back is, and a press there leaves none. Keeping them is
 * where the question starts, so Enter on its own keeps them. Taken off the screen unanswered, as a
 * list that has emptied takes it, it is answered no: an answer still waiting would hold every later
 * press, and come back by itself with the list.
 */
export function ForGood({
  asking,
  onAnswer,
  onClosed,
}: {
  /** How many messages the question is about, or nothing while it is not being asked. */
  asking: number | null;
  /** Told once: `true` to throw them away for good, `false` to keep them. */
  onAnswer: (yes: boolean) => void;
  /** Told once the question has gone, which is when the focus goes back where it was. */
  onClosed?: () => void;
}) {
  const t = useTranslation();
  /** The count the question was asked with, kept while it closes: it says what was answered. */
  const counted = useRef(1);
  if (asking !== null) counted.current = asking;

  const answering = useRef(onAnswer);
  answering.current = onAnswer;
  useEffect(() => () => answering.current(false), []);

  return (
    <AlertDialog
      open={asking !== null}
      onOpenChange={(open) => {
        if (!open) onAnswer(false);
      }}
    >
      <AlertDialogContent
        // No key pressed in here reaches the window: a letter the window took as a shortcut would
        // act on mail behind a question that is about that mail. Escape is the dialog's own.
        onKeyDown={(event) => event.stopPropagation()}
        onEscapeKeyDown={(event) => event.stopPropagation()}
        // Not to a button that opened it: nothing did. Back to what had the focus when it was asked.
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          onClosed?.();
        }}
      >
        <AlertDialogHeader className="sm:group-data-[size=default]/alert-dialog-content:text-start">
          <AlertDialogTitle>
            {t("forGood.asks", { count: counted.current })}
          </AlertDialogTitle>
          <AlertDialogDescription>
            {t("forGood.noWayBack")}
          </AlertDialogDescription>
        </AlertDialogHeader>
        <AlertDialogFooter>
          <AlertDialogCancel>{t("forGood.cancel")}</AlertDialogCancel>
          <AlertDialogAction
            variant="destructive"
            onClick={() => onAnswer(true)}
          >
            {t("forGood.delete")}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
