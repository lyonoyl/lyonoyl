import { folderName } from "@/entities/folder";
import { useI18n } from "@/shared/i18n";
import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";
import type { MailboxTreeDto } from "@/shared/ipc/generated/MailboxTreeDto";
import { DangerMenuItem } from "@/shared/ui/DangerMenuItem";
import {
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
} from "@/shared/ui/primitives/context-menu";

import { moveTo } from "../choosing/carrying";
import { factsOf, type Choice, type ChosenAction } from "../choosing/chosen";
import type { RowMenuWords } from "./rowWords";

/**
 * What can be done to a message, on the row that shows it.
 *
 * On the second button, because the first opens the message. Every entry does exactly what the
 * control elsewhere in the window does — the same call, through the same function — so a message
 * thrown away from here and one thrown away by the key leave the list the same way.
 *
 * Reading is not offered: that is what pressing the row does, and a menu entry for it would be a
 * second answer to a question the row has already answered.
 *
 * On a row among several selected together, every entry does what it says to all of them, the
 * way the reading pane's buttons do, marking reads them all once any of them is unread, and
 * flagging flags them all once any of them is not. What the folders say decides the rest: archiving
 * is greyed where it would file nothing, moving lists the folders of the one folder they are in,
 * junk is greyed where an account keeps none and taken out of it where they all are in it, and in
 * the trash throwing away is for good.
 *
 * The entries alone: drawn only while the menu is open, so a list of rows asks the folders nothing
 * until somebody opens one.
 */
export function RowMenu({
  messageId,
  folderId,
  unread,
  flagged,
  onToggleRead,
  onFlag,
  onArchive,
  onJunk,
  onMove,
  onThrowAway,
  together,
  tree,
  words,
}: {
  messageId: string;
  folderId: FolderIdDto;
  unread: boolean;
  /** Whether the row is marked with a flag, which the entry then takes off. */
  flagged: boolean;
  onToggleRead: (
    messageId: string,
    folderId: FolderIdDto,
    read: boolean,
  ) => void;
  onFlag: (flagged: boolean) => void;
  onArchive: (messageId: string, folderId: FolderIdDto) => void;
  onJunk: (messageId: string, folderId: FolderIdDto, junk: boolean) => void;
  onMove: (messageId: string, folderId: FolderIdDto, to: FolderIdDto) => void;
  onThrowAway: (messageId: string, folderId: FolderIdDto) => void;
  together: Choice | null;
  tree: MailboxTreeDto | null;
  words: RowMenuWords;
}) {
  const { t } = useI18n();
  /** Does it to every message selected together; what the core refuses is said beside them. */
  const toAll = (action: ChosenAction) =>
    together?.act(action).catch(() => {
      /* Said in the reading pane, which shows the selection and what the core said. */
    });
  const markingRead = together === null ? unread : together.unread;
  const flagging = together === null ? !flagged : together.unflagged;
  const facts = together ?? factsOf(tree, [{ messageId, folderId }]);

  return (
    <>
      <ContextMenuItem
        onSelect={() =>
          together === null
            ? onToggleRead(messageId, folderId, unread)
            : toAll({ what: "markRead", read: together.unread })
        }
      >
        {markingRead ? words.markRead : words.markUnread}
      </ContextMenuItem>
      <ContextMenuItem
        onSelect={() =>
          together === null
            ? onFlag(flagging)
            : toAll({ what: "flag", flagged: flagging })
        }
      >
        {flagging ? words.flag : words.unflag}
      </ContextMenuItem>
      <ContextMenuItem
        disabled={!facts.archive}
        onSelect={() =>
          together === null
            ? onArchive(messageId, folderId)
            : toAll({ what: "archive" })
        }
      >
        {words.archive}
      </ContextMenuItem>
      {/* Several from more than one folder have no one move that takes them all, as on the
          reading pane, and are offered none. */}
      {facts.places !== null && (
        <ContextMenuSub>
          {/* The arrow points the way the submenu opens, which is the other way in a language
              written from the right. */}
          <ContextMenuSubTrigger className="rtl:[&>svg:last-child]:mr-auto rtl:[&>svg:last-child]:ml-0 rtl:[&>svg:last-child]:-scale-x-100">
            {words.moveTo}
          </ContextMenuSubTrigger>
          {/* As wide as its longest line rather than as the menu it opens from, at whose width a
              folder's name has no room. */}
          <ContextMenuSubContent className="w-auto max-w-(--radix-context-menu-content-available-width)">
            {facts.places.length === 0 ? (
              <ContextMenuItem disabled>{words.moveNowhere}</ContextMenuItem>
            ) : (
              facts.places.map((folder) => (
                <ContextMenuItem
                  key={folder.folderId}
                  onSelect={() =>
                    moveTo(
                      { messageId, folderId, together, onMove },
                      folder.folderId,
                    )
                  }
                >
                  <span dir="auto">{folderName(folder, t)}</span>
                </ContextMenuItem>
              ))
            )}
          </ContextMenuSubContent>
        </ContextMenuSub>
      )}
      <ContextMenuItem
        disabled={!facts.junk}
        onSelect={() =>
          together === null
            ? onJunk(messageId, folderId, !facts.inJunk)
            : toAll({ what: "junk", junk: !facts.inJunk })
        }
      >
        {facts.inJunk ? words.notJunk : words.junk}
      </ContextMenuItem>
      <ContextMenuSeparator />
      <DangerMenuItem
        onSelect={() =>
          together === null
            ? onThrowAway(messageId, folderId)
            : toAll({ what: "throwAway" })
        }
      >
        {facts.inTrash ? words.deleteForGood : words.throwAway}
      </DangerMenuItem>
    </>
  );
}
