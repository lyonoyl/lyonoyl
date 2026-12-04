import { ListFilter } from "lucide-react";

import type { Translator } from "@/shared/i18n";
import { MenuOnlyUnread } from "./MenuOnlyUnread";
import { PointerHint } from "@/shared/ui/PointerHint";
import { Button } from "@/shared/ui/primitives/button";

/**
 * The strip along the foot of the list: one search box tall, so the list stands between two strips
 * of one height, and its control stands level with the buttons at the foot of the side column. The
 * list's own controls go here, and the search box stays a search box.
 *
 * Its one control, at the far end, shows only unread mail, or all of it again. Its words say what
 * pressing it does, under the pointer and to a reader with no eyes on the screen, so they change
 * with what the list shows; that it is on is drawn, as a pressed control is. The View menu's Only
 * Unread Messages does the same from the menu bar, and is kept in step from here, where the list
 * is.
 */
export function ListFoot({
  unreadOnly,
  onUnreadOnly,
  covered,
  t,
}: {
  /** Whether the list shows only unread mail. */
  unreadOnly: boolean;
  onUnreadOnly: (on: boolean) => void;
  /** Whether a panel or a question covers the window, which the list behind it stays still for. */
  covered: boolean;
  t: Translator;
}) {
  const says = t(unreadOnly ? "list.showAllMessages" : "list.showOnlyUnread");

  return (
    <div className="flex h-[var(--search-row)] shrink-0 items-center border-t border-border px-2">
      <MenuOnlyUnread
        on={unreadOnly}
        offered={!covered}
        onToggle={() => onUnreadOnly(!unreadOnly)}
      />
      <PointerHint label={says} side="top">
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-label={says}
          className={`ms-auto ${unreadOnly ? "bg-accent text-primary" : "text-muted-foreground"}`}
          onClick={() => onUnreadOnly(!unreadOnly)}
        >
          <ListFilter />
        </Button>
      </PointerHint>
    </div>
  );
}
