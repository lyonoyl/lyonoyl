import {
  Archive,
  Flag,
  FolderInput,
  Inbox,
  Mail,
  MailOpen,
  OctagonAlert,
  Trash2,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { folderName } from "@/entities/folder";
import { describeError, useI18n } from "@/shared/i18n";
import type { Asked } from "@/shared/ui/keys";
import { Button } from "@/shared/ui/primitives/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/shared/ui/primitives/dropdown-menu";
import { useMenuByKey } from "@/shared/ui/useMenuByKey";

import type { Choice, ChosenAction } from "./chosen";

/**
 * Several messages selected in the list, said where a message is read, with what can be done to
 * every one of them at once.
 *
 * Each button asks the list to do it, the way the list's own keys and menu do, so a press from
 * here and one from there are the same press: the rows leave together, the line under the list
 * says what became of them, and Cmd+Z brings them all back. What the folders say decides what is
 * offered — archiving greyed where it would file nothing, moving only from one folder, junk greyed
 * where an account keeps none, throwing away for good in the trash — and what the core refused,
 * from here or from any of those, is said here, under the selection it was about.
 */
export function ChosenMessages({
  choice,
  asked = null,
}: {
  choice: Choice;
  /**
   * What a key asked, a new one for each press: the one mail applications throw away with, pressed
   * with the focus away from the list, and the ones that archive, move, flag and take to junk do to
   * all of them what the buttons do. The rest are asked of one message, and there is none here, or
   * of the list.
   */
  asked?: Asked | null;
}) {
  const { t } = useI18n();
  /** While a press is on its way, which a second press would only repeat. */
  const [busy, setBusy] = useState(false);
  /** The folders to move them into, which their button opens and a key. */
  const places = useMenuByKey();
  // Gone from the pane while it was open, the menu is not open when it comes back: messages of one
  // folder chosen after ones of several.
  const closePlaces = places.onOpenChange;
  const movable = choice.places !== null;
  useEffect(() => {
    if (!movable) closePlaces(false);
  }, [movable, closePlaces]);

  function act(action: ChosenAction) {
    if (busy) return;
    setBusy(true);

    choice
      .act(action)
      .catch(() => {
        /* The choice carries what the core said, and it is drawn below. */
      })
      .finally(() => setBusy(false));
  }

  const answered = useRef(asked);
  useEffect(() => {
    if (asked === answered.current) return;
    answered.current = asked;
    if (asked?.what === "throwAway" || asked?.what === "flag") {
      act({ what: asked.what });
    }
    if (asked?.what === "junk" && choice.junk) act({ what: "junk" });
    if (asked?.what === "archive" && choice.archive) act({ what: "archive" });
    if (asked?.what === "moveTo" && movable && !busy) places.openByKey();
    // Only a press is answered; what is selected is read as it stands then.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [asked]);

  return (
    <div className="m-auto flex max-w-md flex-col items-center gap-4 p-8 text-center">
      <h2 className="text-base font-medium text-foreground">
        {t("chosen.title", { count: choice.chosen.length })}
      </h2>

      {/* Words beside the pictures, unlike the reader's row of icons: there is room here, and
          nothing else on the pane to tell the buttons apart by. Wrapped rather than cut short,
          since a language can need another line for them. */}
      <div className="flex flex-wrap justify-center gap-2">
        <Button
          variant="outline"
          size="sm"
          disabled={busy || !choice.archive}
          onClick={() => act({ what: "archive" })}
        >
          <Archive />
          {t("chosen.archive")}
        </Button>

        {/* Selected from several folders, or several accounts, there is no one move for all of
            them, and none is offered. */}
        {choice.places !== null && (
          <DropdownMenu open={places.open} onOpenChange={places.onOpenChange}>
            <DropdownMenuTrigger asChild>
              <Button variant="outline" size="sm" disabled={busy}>
                <FolderInput />
                {t("chosen.moveTo")}
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent
              onCloseAutoFocus={places.onCloseAutoFocus}
              className="w-auto max-w-(--radix-dropdown-menu-content-available-width)"
            >
              {choice.places.length === 0 ? (
                <DropdownMenuItem disabled>
                  {t("chosen.moveNowhere")}
                </DropdownMenuItem>
              ) : (
                choice.places.map((folder) => (
                  <DropdownMenuItem
                    key={folder.folderId}
                    onSelect={() =>
                      act({ what: "moveTo", folderId: folder.folderId })
                    }
                  >
                    <span dir="auto">{folderName(folder, t)}</span>
                  </DropdownMenuItem>
                ))
              )}
            </DropdownMenuContent>
          </DropdownMenu>
        )}

        <Button
          variant="outline"
          size="sm"
          disabled={busy || !choice.junk}
          onClick={() => act({ what: "junk", junk: !choice.inJunk })}
        >
          {choice.inJunk ? <Inbox /> : <OctagonAlert />}
          {choice.inJunk ? t("chosen.notJunk") : t("chosen.junk")}
        </Button>

        <Button
          variant="outline"
          size="sm"
          disabled={busy}
          onClick={() => act({ what: "throwAway" })}
        >
          <Trash2 />
          {choice.inTrash ? t("chosen.deleteForGood") : t("chosen.delete")}
        </Button>

        <Button
          variant="outline"
          size="sm"
          disabled={busy}
          onClick={() => act({ what: "markRead", read: choice.unread })}
        >
          {choice.unread ? <MailOpen /> : <Mail />}
          {choice.unread ? t("chosen.markRead") : t("chosen.markUnread")}
        </Button>

        <Button
          variant="outline"
          size="sm"
          disabled={busy}
          onClick={() => act({ what: "flag", flagged: choice.unflagged })}
        >
          <Flag
            className={
              choice.unflagged ? undefined : "fill-current text-flag"
            }
          />
          {choice.unflagged ? t("chosen.flag") : t("chosen.unflag")}
        </Button>
      </div>

      {choice.refused !== null && (
        <p role="alert" className="text-sm text-muted-foreground">
          {describeError(choice.refused, t)}
        </p>
      )}
    </div>
  );
}
