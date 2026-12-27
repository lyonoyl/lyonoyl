import { isCommandError } from "@/shared/ipc/client";
import type { ChosenDto } from "@/shared/ipc/generated/ChosenDto";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";

/**
 * A filing as the window tells it: the list closes up over it, the line under the list says what
 * became of it, and the key takes it back. Here rather than in any one of those, because all three
 * have to agree on which message a press is named by and which go with it.
 */

/** A message just filed away or thrown out, as the pane that did it describes it. */
export interface Filed {
  messageId: string;
  folderId: FolderIdDto;
  /**
   * `erased` is thrown away for good, which nothing brings back, and `unjunked` is out of junk and
   * into the inbox.
   */
  what:
    | "archived"
    | "deleted"
    | "erased"
    | "junked"
    | "moved"
    | "read"
    | "unjunked";
  /**
   * The others the same press filed, when several messages were chosen: each with the folder it
   * was filed from. None when one message was, which is most of the time.
   */
  others?: ChosenDto[];
}

/**
 * What the key takes back: the last message somebody filed away or threw out themselves, or
 * `"forGood"` once the trash has been emptied after it, which nothing brings back.
 *
 * A message marked read by being opened is never one. Nobody asked for that, and the next message
 * opens and is marked the moment the one being read is thrown away: counted, it would stand between
 * the key and the message somebody wants back.
 */
export type PutAway = Filed | "forGood";

/**
 * A press the core refused before it wrote anything, said where the line under the list says what
 * became of a press: a control in the list has nowhere else to say it.
 */
export interface Refused {
  refused: CommandError;
}

/** What the line under the list is about. */
export type Notice = PutAway | Refused;

export function isRefused(notice: Notice): notice is Refused {
  return typeof notice === "object" && "refused" in notice;
}

/**
 * Every message of one filing, the one it is named by first: the order a press leaves the list in,
 * is said in, and comes back in.
 */
export function filedTogether<T extends { messageId: string }>(
  named: T,
  others: readonly T[] = [],
): T[] {
  return [named, ...others];
}

/** The same the other way round: the message a press is named by, and the others of it. */
export function namedAndOthers<T>(
  together: readonly T[],
): { named: T; others: T[] } | null {
  const [named, ...others] = together;
  return named === undefined ? null : { named, others };
}

/** What the core said when it refused, as the window keeps it, whatever came back. */
export function refusalOf(reason: unknown): CommandError {
  return isCommandError(reason)
    ? reason
    : { code: "internal", message: "", path: null };
}
