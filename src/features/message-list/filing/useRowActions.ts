import { useCallback, useEffect, useRef } from "react";

import {
  archiveMessage,
  deleteMessage,
  flagMessages,
  junkMessages,
  markMessageRead,
  moveMessage,
  tryActionAgain,
  unflagConversations,
} from "@/shared/ipc/client";
import type { ChosenDto } from "@/shared/ipc/generated/ChosenDto";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";
import type { ListRowDto } from "@/shared/ipc/generated/ListRowDto";
import type { MailboxTreeDto } from "@/shared/ipc/generated/MailboxTreeDto";

import { factsOf, type ChosenAction } from "../choosing/chosen";
import { refusalOf, type Filed } from "./filed";
import type { FlagAsked } from "../MessageListProps";
import type { MessageWindows } from "../useMessageWindows";

/**
 * What is done to one message from the list: by its row's menu, by a key, by the menu bar, and by
 * the reader where flagging is concerned, since what shows a flag is the list.
 *
 * One function an action, whichever control asked, and that is the whole reason this is a hook of
 * its own: the key and the menu item must do the same work, the guard that stops a second press
 * while the first is going and the line that plays the row out included. Two copies is how a
 * control that looks the same starts behaving differently.
 *
 * Throwing away is into the trash, and for good where the message is in it already, which asks
 * first. What the core refuses is said under the list, the one place a control in it can say it.
 */
export function useRowActions({
  windows: { showMarks, positionOf, reread },
  tree,
  flagAsked = null,
  onFiled,
  onMarking,
  onRefused,
  onShownRead,
  onShownFlag,
  askForGood,
}: {
  windows: Pick<MessageWindows, "showMarks" | "positionOf" | "reread">;
  tree: MailboxTreeDto | null;
  /** A press on the message being read made over it: a new one each time, answered once. */
  flagAsked?: FlagAsked | null;
  onFiled?: (filed: Filed) => void;
  onMarking?: (
    folderId: FolderIdDto,
    read: boolean,
    written: Promise<number>,
  ) => void;
  onRefused?: (refused: CommandError) => void;
  /** Told of a dot changed, so what is selected with that message says what it now is. */
  onShownRead?: (messageIds: readonly string[], read: boolean) => void;
  /** Told of a flag put on or taken off here, for whoever shows the message being read. */
  onShownFlag?: (messageIds: readonly string[], flagged: boolean) => void;
  askForGood: (count: number) => Promise<boolean>;
}) {
  /** Whether a throw is still being answered, so held-down keys throw one message away. */
  const throwing = useRef(false);
  /** The folders and the rows as they are when a press is answered, not when it was made. */
  const now = useRef({ tree, positionOf });
  now.current = { tree, positionOf };

  const refused = useCallback(
    (reason: unknown) => onRefused?.(refusalOf(reason)),
    [onRefused],
  );

  // Shown before it is written down, and put back if the writing fails. The core answers with the
  // same thing once it has it — it lays what a person asked for over what the server knows — so
  // this only spares the round trip, at the one moment where a delay is felt.
  const toggleRead = useCallback(
    (messageId: string, folderId: FolderIdDto, read: boolean) => {
      const shown = showMarks([messageId], { unread: !read });
      onShownRead?.([messageId], read);

      const written = markMessageRead(messageId, folderId, read);
      onMarking?.(folderId, read, written);
      written.then(shown.written, () => {
        shown.refused();
        onShownRead?.([messageId], !read);
      });
    },
    [showMarks, onMarking, onShownRead],
  );

  /** The same for a flag, on this one message whatever conversation it is in. */
  const toggleFlag = useCallback(
    (messageId: string, folderId: FolderIdDto, flagged: boolean) => {
      const shown = showMarks([messageId], { flagged });
      onShownFlag?.([messageId], flagged);

      flagMessages([{ messageId, folderId }], flagged).then(
        () => {
          shown.written();
          // No row shows it, so it is one of a conversation whose row shows another. Whether that
          // row is marked by any of the rest is not known here, and the core is asked.
          if (now.current.positionOf(messageId) === null) reread();
        },
        () => {
          shown.refused();
          onShownFlag?.([messageId], !flagged);
        },
      );
    },
    [showMarks, reread, onShownFlag],
  );

  /**
   * What a row's menu does about the mark on it: flags the message the row shows, or takes the mark
   * off, which on a conversation's row is taking the flag off every message it is there for.
   */
  const flagRow = useCallback(
    ({ messageId, folderId, conversationId }: ListRowDto, flagged: boolean) => {
      if (folderId === null) return;
      if (flagged || conversationId === null) {
        toggleFlag(messageId, folderId, flagged);
        return;
      }

      const shown = showMarks([messageId], {
        flagged: false,
        othersFlagged: false,
      });
      unflagConversations([{ messageId, folderId }]).then((unflagged) => {
        shown.written();
        // The lines of the others, where the conversation is open, and the reader on one of them.
        // The row's own message is as the last press on it left it, which may be a later one.
        const others = unflagged
          .map((one) => one.messageId)
          .filter((id) => id !== messageId);
        showMarks(others, { flagged: false }).written();
        onShownFlag?.(others, false);
      }, shown.refused);
    },
    [showMarks, toggleFlag, onShownFlag],
  );

  const flagAnswered = useRef(flagAsked);
  useEffect(() => {
    if (flagAsked === flagAnswered.current) return;
    flagAnswered.current = flagAsked;
    if (flagAsked === null) return;
    toggleFlag(flagAsked.messageId, flagAsked.folderId, flagAsked.flagged);
  }, [flagAsked, toggleFlag]);

  /** Throwing a message away, wherever it was asked for: for good, once asked, in the trash. */
  const throwAway = useCallback(
    async (messageId: string, folderId: FolderIdDto) => {
      if (throwing.current) return;
      throwing.current = true;

      try {
        const forGood = factsOf(now.current.tree, [
          { messageId, folderId },
        ]).inTrash;
        if (forGood && !(await askForGood(1))) return;
        // Nothing to play out for a message that was in the trash already.
        if (!(await deleteMessage(messageId, folderId, forGood))) return;
        onFiled?.({
          messageId,
          folderId,
          what: forGood ? "erased" : "deleted",
        });
      } catch (reason) {
        refused(reason);
      } finally {
        throwing.current = false;
      }
    },
    [askForGood, onFiled, refused],
  );

  /** The same, for filing a message in a folder its row's menu names. */
  const move = useCallback(
    (messageId: string, folderId: FolderIdDto, to: FolderIdDto) => {
      moveMessage(messageId, folderId, to).then((filed) => {
        if (filed) onFiled?.({ messageId, folderId, what: "moved" });
      }, refused);
    },
    [onFiled, refused],
  );

  /** The same, for filing a message where the account keeps what it is done with. */
  const archive = useCallback(
    (messageId: string, folderId: FolderIdDto) => {
      archiveMessage(messageId, folderId).then((filed) => {
        if (filed) onFiled?.({ messageId, folderId, what: "archived" });
      }, refused);
    },
    [onFiled, refused],
  );

  /** The same, for moving a message to junk, or out of it into the inbox. */
  const junk = useCallback(
    (messageId: string, folderId: FolderIdDto, isJunk: boolean) => {
      junkMessages([{ messageId, folderId }], isJunk).then((moved) => {
        if (moved.length > 0)
          onFiled?.({
            messageId,
            folderId,
            what: isJunk ? "junked" : "unjunked",
          });
      }, refused);
    },
    [onFiled, refused],
  );

  /** Does to the message being read what an item of the menu bar asks. */
  const act = useCallback(
    (action: ChosenAction, { messageId, folderId }: ChosenDto) => {
      if (action.what === "archive") archive(messageId, folderId);
      else if (action.what === "moveTo")
        move(messageId, folderId, action.folderId);
      else if (action.what === "markRead")
        toggleRead(messageId, folderId, action.read ?? true);
      else if (action.what === "flag")
        toggleFlag(messageId, folderId, action.flagged ?? true);
      else if (action.what === "junk")
        junk(messageId, folderId, action.junk ?? true);
      else void throwAway(messageId, folderId);
    },
    [archive, move, toggleRead, toggleFlag, junk, throwAway],
  );

  // What a person does with the explanation on a row. The window is not told the outcome: the row
  // stops explaining itself when the next window says so, which is when the core has actually put
  // the instruction back.
  const tryAgain = useCallback(
    (messageId: string, folderId: FolderIdDto) => {
      tryActionAgain(messageId, folderId)
        // Back in the queue, which is what the next read shows: on its way rather than stopped.
        .then(reread)
        .catch(() => {
          /* The explanation stays on the row, which is the honest answer to "it did not happen". */
        });
    },
    [reread],
  );

  return {
    toggleRead,
    flagRow,
    throwAway,
    move,
    archive,
    junk,
    act,
    tryAgain,
  };
}
