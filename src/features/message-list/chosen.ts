import {
  archiveFor,
  keepsJunk,
  roleIn,
  whereItCanGo,
} from "@/entities/folder";
import type { ChosenDto } from "@/shared/ipc/generated/ChosenDto";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import type { FolderDto } from "@/shared/ipc/generated/FolderDto";
import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";
import type { ListRowDto } from "@/shared/ipc/generated/ListRowDto";
import type { MailboxTreeDto } from "@/shared/ipc/generated/MailboxTreeDto";

/**
 * Several messages selected together in the list, and what the window is told about them.
 *
 * Which rows a stretch covers and which a click adds or takes out is arithmetic over rows, with no
 * React in it, and the list's clicks and its keys have to give the same answer: so it is here, as
 * `places.ts` is. What can be done to them is said here too, because the list does it, and the
 * reading pane, the row's menu and the menu bar offer it, and all of them must mean the same thing.
 */

/**
 * A message selected: the copy in the folder it was selected in, whether it is unread, and whether
 * its row is marked with a flag, by it or by another message of the conversation the row stands for.
 */
export type One = ChosenDto & { unread: boolean; flagged: boolean };

/**
 * The messages selected together, by message, in the order they were selected: never one alone,
 * which is the list's own selection of the message being read.
 */
export type Picked = ReadonlyMap<string, One>;

/** Nothing selected together. */
export const NONE: Picked = new Map();

/**
 * What can be done to every message selected together, as one press.
 *
 * `throwAway` is what the key and the trash can button mean: into the trash, or for good where
 * every one of them is in it already. `markRead` without `read` marks them read while any of them
 * is unread, and unread otherwise, `flag` without `flagged` flags them while any of them is not
 * flagged, and takes their flags off otherwise, and `junk` without `junk` moves them to junk while
 * any of them is not in it, and out of it otherwise. All of these are decided against what is
 * selected when the press is made, which a selection still being gathered is not yet.
 */
export type ChosenAction =
  | { what: "archive" }
  | { what: "delete" }
  | { what: "deleteForGood" }
  | { what: "throwAway" }
  | { what: "moveTo"; folderId: FolderIdDto }
  | { what: "markRead"; read?: boolean }
  | { what: "flag"; flagged?: boolean }
  | { what: "junk"; junk?: boolean };

/**
 * What the folders say about messages: which of the controls that act on them would do anything,
 * read from the one tree of folders every control asks.
 */
export interface Facts {
  /**
   * Whether every one of them is in its account's trash, where throwing away is for good: the
   * trash is the folder a way back would bring them out of.
   */
  inTrash: boolean;
  /**
   * Whether archiving would file any of them: every account they are in has a folder the core
   * says archiving files into, its archive or, as on Gmail, all its mail, and not every one of them
   * is in it already.
   */
  archive: boolean;
  /** Whether every one of them is in its account's junk, which is where they come out of it. */
  inJunk: boolean;
  /** Whether they could be moved to junk, or out of it: every account they are in keeps junk. */
  junk: boolean;
  /**
   * The folders all of them could be moved to: the other folders of the one folder they are in that
   * take messages. Nothing when they are in more than one, which no one move takes, or while the
   * folders cannot be read.
   */
  places: FolderDto[] | null;
}

/** Several messages selected in the list, as the reading pane and the menus are told of them. */
export interface Choice extends Facts {
  /** The messages, in the order they were selected. */
  chosen: ChosenDto[];
  /** Whether any of them is unread, which marking them read would change. */
  unread: boolean;
  /** Whether any of them is read, which marking them unread would change. */
  read: boolean;
  /** Whether any of them is flagged, which taking their flags off would change. */
  flagged: boolean;
  /** Whether any of them is not flagged, which flagging them would change. */
  unflagged: boolean;
  /**
   * Why the core refused the last press, whichever control made it, until the selection changes:
   * a refusal said under a different set of messages is about messages nobody pressed.
   */
  refused: CommandError | null;
  /**
   * Does to every one of them what a control asked, the way the list's own keys and menu do, and
   * settles once the core has written it down, or refuses with what it said. Throwing them away for
   * good asks first, and settles with nothing done when the answer is no.
   */
  act: (action: ChosenAction) => Promise<void>;
}

/**
 * A row as a message to act on, or nothing for a row still loading, and for one in no folder this
 * device knows, which nothing is done to.
 */
export function asChosen(row: ListRowDto | undefined): One | null {
  return row?.folderId == null
    ? null
    : {
        messageId: row.messageId,
        folderId: row.folderId,
        unread: row.unread,
        flagged: isMarked(row),
      };
}

/**
 * Whether a row is marked with a flag: by the message it shows, or by another message of the
 * conversation it stands for, so a reply arriving does not hide that one was flagged.
 */
export function isMarked(row: ListRowDto): boolean {
  return row.flagged || row.othersFlagged;
}

/** Messages as the core names them: the message, and the copy that is acted on. */
export function named(several: Iterable<ChosenDto>): ChosenDto[] {
  return Array.from(several, ({ messageId, folderId }) => ({
    messageId,
    folderId,
  }));
}

/**
 * Every row from one place to the other, either way round, as messages to act on: a row still
 * loading or in no folder here is left out.
 */
export function stretch(
  from: number,
  to: number,
  rowAt: (index: number) => ListRowDto | undefined,
): Picked {
  const picked = new Map<string, One>();
  for (
    let index = Math.min(from, to);
    index <= Math.max(from, to);
    index += 1
  ) {
    const one = asChosen(rowAt(index));
    if (one !== null) picked.set(one.messageId, one);
  }
  return picked;
}

/**
 * Every member of a view from one message to the other, either way round, or nothing when either
 * is not among them: the view has moved on, and what the list holds is all that can be selected.
 */
export function between(
  members: readonly One[],
  from: string,
  to: string,
): Picked | null {
  const first = members.findIndex((one) => one.messageId === from);
  const last = members.findIndex((one) => one.messageId === to);
  if (first === -1 || last === -1) return null;

  return new Map(
    members
      .slice(Math.min(first, last), Math.max(first, last) + 1)
      .map((one) => [one.messageId, one]),
  );
}

/** What is selected with one message added to it, or taken out where it was there already. */
export function toggled(picked: Picked, one: One): Picked {
  const next = new Map(picked);
  if (next.has(one.messageId)) next.delete(one.messageId);
  else next.set(one.messageId, one);
  return next;
}

/** The message selected last, which is where the list's own selection stands among them. */
export function lastOf(picked: Picked): One | undefined {
  let last: One | undefined;
  for (const one of picked.values()) last = one;
  return last;
}

/**
 * What the folders say about these messages, asked once a folder: a selection of everything is a
 * hundred thousand messages in a handful of folders.
 *
 * While the folders have not been read, archiving and moving to junk are offered as they would be
 * anywhere and the core's refusal says what it must; nothing is taken to be in the trash, since
 * throwing away for good is the one thing here that cannot be taken back.
 */
export function factsOf(
  tree: MailboxTreeDto | null,
  chosen: Iterable<ChosenDto>,
): Facts {
  const folders = new Set(Array.from(chosen, (one) => one.folderId));
  if (tree === null || folders.size === 0) {
    return {
      inTrash: false,
      archive: true,
      inJunk: false,
      junk: true,
      places: null,
    };
  }

  const roles = [...folders].map((folder) => roleIn(tree, folder));
  const [only] = folders;
  return {
    inTrash: roles.every((role) => role === "trash"),
    archive:
      [...folders].every((folder) => archiveFor(tree, folder) !== null) &&
      [...folders].some((folder) => archiveFor(tree, folder) !== folder),
    inJunk: roles.every((role) => role === "junk"),
    junk: [...folders].every((folder) => keepsJunk(tree, folder)),
    places: folders.size === 1 ? whereItCanGo(tree, only) : null,
  };
}
