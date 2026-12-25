import { invoke } from "@tauri-apps/api/core";

import type { ChosenDto } from "./generated/ChosenDto";
import type { FolderIdDto } from "./generated/FolderIdDto";

/**
 * What a person does to their mail: marking it, filing it, throwing it away, and taking that back.
 *
 * The window reaches these through the client, which passes them on whole. Each has a sibling for
 * several messages chosen together, or takes several itself, and the core takes them as one press:
 * it looks every one of them up before it writes any down, refuses the whole press where it would
 * refuse one of them, writes the press whole or not at all, and tells the server, and the counts
 * beside the folders, once. A press that files answers with the messages it filed: one already
 * where the press would put it is not among them.
 */

/**
 * Marks a message read, or unread, in the folder the row stands for.
 *
 * Answers as soon as the intention is written down, not when the server has been told: the two are
 * different moments, and the point of writing it down is that a click works with no network. What
 * it answers with is where the write stands among everything asked for, which a read of the sidebar
 * answers with too.
 */
export function markMessageRead(
  messageId: string,
  folderId: FolderIdDto,
  read: boolean,
): Promise<number> {
  return invoke<number>("mark_message_read", { messageId, folderId, read });
}

/** The same for several messages, answering with where the press stands, as one write does. */
export function markMessagesRead(
  chosen: ChosenDto[],
  read: boolean,
): Promise<number> {
  return invoke<number>("mark_messages_read", { chosen, read });
}

/**
 * Flags the messages named, or takes their flags off, each alone whatever conversation it is in.
 *
 * Written down here and told to the server later, as marking read is. It answers with nothing: no
 * count beside a folder moves with a flag.
 */
export function flagMessages(
  chosen: ChosenDto[],
  flagged: boolean,
): Promise<void> {
  return invoke<void>("flag_messages", { chosen, flagged });
}

/**
 * Takes the flag off every message that marks the rows of these conversations, each named by the
 * message its row shows, and answers with the messages it took it off.
 *
 * Which messages those are, is the core's business: a row says that its conversation is flagged,
 * and not by which message of it.
 */
export function unflagConversations(chosen: ChosenDto[]): Promise<ChosenDto[]> {
  return invoke<ChosenDto[]>("unflag_conversations", { chosen });
}

/**
 * Files a message in another folder, and answers whether it did: not when it is there already.
 *
 * Written down here and told to the server later, like everything else a person asks for.
 */
export function moveMessage(
  messageId: string,
  folderId: FolderIdDto,
  toFolderId: FolderIdDto,
): Promise<boolean> {
  return invoke<boolean>("move_message", { messageId, folderId, toFolderId });
}

/** The same for several messages of one account. */
export function moveMessages(
  chosen: ChosenDto[],
  toFolderId: FolderIdDto,
): Promise<ChosenDto[]> {
  return invoke<ChosenDto[]>("move_messages", { chosen, toFolderId });
}

/**
 * Files a message where the account keeps mail it has finished with, and answers whether it did:
 * not when it is in the archive already.
 *
 * Which folder that is, is the core's business: an interface that had to know would be wrong on the
 * day an account gains one.
 */
export function archiveMessage(
  messageId: string,
  folderId: FolderIdDto,
): Promise<boolean> {
  return invoke<boolean>("archive_message", { messageId, folderId });
}

/** The same for several messages, each filed where its own account keeps finished mail. */
export function archiveMessages(chosen: ChosenDto[]): Promise<ChosenDto[]> {
  return invoke<ChosenDto[]>("archive_messages", { chosen });
}

/**
 * Moves messages to junk, each into the folder its own account's server marks for it, or out of
 * junk, each into its account's inbox, and answers with the ones it moved: not one that is already
 * what it is called. One message is a press of one.
 */
export function junkMessages(
  chosen: ChosenDto[],
  junk: boolean,
): Promise<ChosenDto[]> {
  return invoke<ChosenDto[]>("junk_messages", { chosen, junk });
}

/**
 * Throws away everything one folder holds, for good, and answers with the messages it threw away,
 * which the list takes out at once.
 *
 * One instruction per message, queued the same way a single deletion is: nothing here is a second
 * path for the same act. There is no way back from these -- what the trash keeps is what a person
 * already decided to be rid of, and this is them saying it a second time.
 */
export function emptyFolder(folderId: FolderIdDto): Promise<ChosenDto[]> {
  return invoke<ChosenDto[]>("empty_folder", { folderId });
}

/**
 * How many messages emptying a folder takes now, which is what the question before it names.
 *
 * Not what the list holds: a message deleted a moment ago keeps its row until its server answers,
 * and emptying does not take it again; and under a filter of unread mail the list shows only part
 * of what goes.
 */
export function emptyingTakes(folderId: FolderIdDto): Promise<number> {
  return invoke<number>("emptying_takes", { folderId });
}

/**
 * Throws a message away, in the sense the person meant, and answers whether it did: not into the
 * trash when it is there already. For good only from the trash.
 *
 * `permanently` is the difference between something they can get back and something they cannot.
 */
export function deleteMessage(
  messageId: string,
  folderId: FolderIdDto,
  permanently = false,
): Promise<boolean> {
  return invoke<boolean>("delete_message", {
    messageId,
    folderId,
    permanently,
  });
}

/** The same for several messages: into the trash, where not one of them is there already. */
export function deleteMessages(
  chosen: ChosenDto[],
  permanently = false,
): Promise<ChosenDto[]> {
  return invoke<ChosenDto[]>("delete_messages", { chosen, permanently });
}

/**
 * Takes back the last filing of a message — the move, or the delete.
 *
 * Answers whether the message is coming back: the filing was still waiting or had stopped, and is
 * gone, leaving whatever the server did of it, or the server had carried it out, and a way back is
 * asked for. `false` when nothing can be done: deleted for good, forgotten, or no longer where it
 * was asked about.
 */
export function undoAction(
  messageId: string,
  folderId: FolderIdDto,
): Promise<boolean> {
  return invoke("undo_action", { messageId, folderId });
}

/**
 * The same for several messages filed by one press, answering with the ones that are coming back:
 * each of the others has nothing that can be done, for one of the reasons one message has. Each
 * way back is written on its own, as one message's is, so a press taken back is not one write.
 */
export function undoActions(chosen: ChosenDto[]): Promise<ChosenDto[]> {
  return invoke("undo_actions", { chosen });
}

/**
 * Puts an instruction that stopped back in the queue.
 *
 * What a person does with the explanation on the row. The core starts it over rather than
 * continuing where it left off: asking again is a decision, not the next retry of an old one.
 */
export function tryActionAgain(
  messageId: string,
  folderId: FolderIdDto,
): Promise<void> {
  return invoke("try_action_again", { messageId, folderId });
}
