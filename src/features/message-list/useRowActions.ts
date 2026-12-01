import { useCallback, useRef } from "react";

import {
  archiveMessage,
  deleteMessage,
  markMessageRead,
  moveMessage,
  tryActionAgain,
} from "@/shared/ipc/client";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";
import type { MailboxTreeDto } from "@/shared/ipc/generated/MailboxTreeDto";

import { factsOf } from "./chosen";
import { refusalOf, type Filed } from "./filed";
import type { MessageWindows } from "./useMessageWindows";

/**
 * What is done to one message from the list: by its row's menu, by a key, by the menu bar.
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
  windows: { showRead, readWritten, reread },
  tree,
  onFiled,
  onMarking,
  onRefused,
  onShownRead,
  askForGood,
}: {
  windows: Pick<MessageWindows, "showRead" | "readWritten" | "reread">;
  tree: MailboxTreeDto | null;
  onFiled?: (filed: Filed) => void;
  onMarking?: (
    folderId: FolderIdDto,
    read: boolean,
    written: Promise<number>,
  ) => void;
  onRefused?: (refused: CommandError) => void;
  /** Told of a dot changed, so what is selected with that message says what it now is. */
  onShownRead?: (messageIds: readonly string[], read: boolean) => void;
  askForGood: (count: number) => Promise<boolean>;
}) {
  /** Whether a throw is still being answered, so held-down keys throw one message away. */
  const throwing = useRef(false);
  /** The folders as they are when the press comes, rather than when the callback was made. */
  const treeNow = useRef(tree);
  treeNow.current = tree;

  const refused = useCallback(
    (reason: unknown) => onRefused?.(refusalOf(reason)),
    [onRefused],
  );

  // Shown before it is written down, and put back if the writing fails. The core answers with the
  // same thing once it has it — it lays what a person asked for over what the server knows — so
  // this only spares the round trip, at the one moment where a delay is felt.
  const toggleRead = useCallback(
    (messageId: string, folderId: FolderIdDto, read: boolean) => {
      showRead([messageId], read);
      onShownRead?.([messageId], read);

      const written = markMessageRead(messageId, folderId, read);
      onMarking?.(folderId, read, written);
      written
        .catch(() => {
          showRead([messageId], !read);
          onShownRead?.([messageId], !read);
        })
        .finally(() => readWritten([messageId]));
    },
    [showRead, readWritten, onMarking, onShownRead],
  );

  /** Throwing a message away, wherever it was asked for: for good, once asked, in the trash. */
  const throwAway = useCallback(
    async (messageId: string, folderId: FolderIdDto) => {
      if (throwing.current) return;
      throwing.current = true;

      try {
        const forGood = factsOf(treeNow.current, [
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

  return { toggleRead, throwAway, move, archive, tryAgain };
}
