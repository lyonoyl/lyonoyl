import { useEffect } from "react";

import { useTranslation } from "@/shared/i18n";
import { panelUp } from "@/shared/ui/panelsUp";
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
 * The question asked before a message that says a file goes with it is sent with none.
 *
 * Over the message rather than instead of it, since what it asks about is in the text behind it.
 * It starts on going back to the message, so Enter on its own sends nothing, and Escape goes back
 * as well. The window counts it as covering it: its keys and the menu bar stand still meanwhile.
 */
export function ForgottenAttachment({
  asking,
  onAttach,
  onSend,
  onAnswered,
  onClosed,
}: {
  asking: boolean;
  onAttach: () => void;
  onSend: () => void;
  /** Told of every answer, going back to the message among them, which is nothing but this. */
  onAnswered: () => void;
  /** Told once the question has gone, which is when the focus goes back into the message. */
  onClosed: () => void;
}) {
  const t = useTranslation();
  useEffect(() => (asking ? panelUp() : undefined), [asking]);

  return (
    <AlertDialog
      open={asking}
      onOpenChange={(open) => {
        if (!open) onAnswered();
      }}
    >
      <AlertDialogContent
        // Three buttons in one row, which in Spanish take more than the width of a question of two.
        className="data-[size=default]:sm:max-w-lg"
        // No key pressed in here reaches the window, Escape among them: it leaves the question,
        // and handed on it would leave the message.
        onKeyDown={(event) => event.stopPropagation()}
        onEscapeKeyDown={(event) => event.stopPropagation()}
        onCloseAutoFocus={(event) => {
          event.preventDefault();
          onClosed();
        }}
      >
        <AlertDialogHeader className="sm:group-data-[size=default]/alert-dialog-content:text-start">
          <AlertDialogTitle>{t("compose.forgotAttachment")}</AlertDialogTitle>
          <AlertDialogDescription>
            {t("compose.forgotAttachmentBody")}
          </AlertDialogDescription>
        </AlertDialogHeader>
        {/* Answered once: the buttons stay on the screen while the question fades, and a second
            press there would send a second message. */}
        <AlertDialogFooter>
          <AlertDialogCancel>{t("compose.cancel")}</AlertDialogCancel>
          <AlertDialogAction
            variant="outline"
            onClick={() => {
              if (asking) onSend();
            }}
          >
            {t("compose.forgotAttachmentSend")}
          </AlertDialogAction>
          <AlertDialogAction
            onClick={() => {
              if (asking) onAttach();
            }}
          >
            {t("compose.attach")}
          </AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
