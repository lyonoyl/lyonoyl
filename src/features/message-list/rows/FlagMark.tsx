import { Flag } from "lucide-react";

/**
 * The small flag on a flagged message: on its row, and on its line inside an open conversation.
 *
 * In the palette's own red, so a flagged message is found by a glance down the list, and filled,
 * where the flag that puts one on is an outline, so what has been done to a message is not mistaken
 * for what could be. Nothing to press: the row has a menu, and the message a button.
 */
export function FlagMark({ said }: { said: string }) {
  return (
    <Flag
      role="img"
      aria-label={said}
      className="size-3 shrink-0 self-center fill-current text-flag"
    />
  );
}
