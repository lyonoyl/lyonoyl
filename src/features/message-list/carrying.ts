import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";
import type { MailboxTreeDto } from "@/shared/ipc/generated/MailboxTreeDto";
import type { CarriedMail } from "@/shared/ui/carriedMail";

import { factsOf, type Choice } from "./chosen";

/** A row's message, and what it is filed with: the messages selected together with it, if any. */
type Filing = {
  messageId: string;
  folderId: FolderIdDto;
  together: Choice | null;
  onMove: (messageId: string, folderId: FolderIdDto, to: FolderIdDto) => void;
};

/**
 * Files what a row's Move To files: that message alone, or every message selected together with
 * it. The menu's entries and a drop on a folder in the sidebar both go through this, so the two
 * file the same way.
 */
export function moveTo(
  { messageId, folderId, together, onMove }: Filing,
  to: FolderIdDto,
): void {
  if (together === null) {
    onMove(messageId, folderId, to);
    return;
  }
  together.act({ what: "moveTo", folderId: to }).catch(() => {
    // Said in the reading pane, which shows the selection and what the core said.
  });
}

/**
 * What dragging a row carries: what its menu's Move To would file, to the folders it offers.
 *
 * The same answer as the menu's, from the same facts: on a row among several selected together it
 * is all of them, into the folders they could all go to, and on any other row it is that message
 * alone. Nothing where Move To offers nowhere, which is several from more than one folder, or a
 * folder with nowhere else in its account to file to.
 */
export function carriedBy({
  messageId,
  folderId,
  together,
  tree,
  onMove,
}: {
  messageId: string;
  folderId: FolderIdDto;
  together: Choice | null;
  tree: MailboxTreeDto | null;
  onMove: (messageId: string, folderId: FolderIdDto, to: FolderIdDto) => void;
}): CarriedMail | null {
  const facts = together ?? factsOf(tree, [{ messageId, folderId }]);
  const into = facts.places?.map((folder) => folder.folderId) ?? [];
  if (into.length === 0) return null;

  return {
    into,
    fileInto: (to) => moveTo({ messageId, folderId, together, onMove }, to),
  };
}
