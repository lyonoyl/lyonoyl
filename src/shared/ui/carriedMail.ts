import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";

/**
 * Mail picked up in the list and carried over the sidebar.
 *
 * The list and the sidebar are features that know nothing of each other, and a drag from one to
 * the other is this one value: the list says what it picked up, where that may be filed and how it
 * files it, and a folder's row asks whether it takes it and hands it over. One drag at a time, in
 * one window, so one value.
 *
 * Held here rather than in the drag's own data. While the pointer is over a row, what a drag
 * carries can be asked for its kinds and nothing more, so a row could not tell from it where the
 * mail may go; and the drag's data is what another application under the pointer is handed.
 */
export type CarriedMail = {
  /** The folders every message carried may be filed in: the ones the row's Move To offers. */
  into: readonly FolderIdDto[];
  /** Files what is carried in one of them, as Move To does, with the same way back. */
  fileInto: (folderId: FolderIdDto) => void;
};

/**
 * The kind of thing a drag of mail says it carries, under a type no other application knows: a row
 * asks it before it takes a drop, so a drag of anything else is never taken for mail.
 */
export const CARRYING_MAIL = "application/x-lyonoyl-mail";

let carried: CarriedMail | null = null;

/** Mail is picked up. */
export function carryMail(mail: CarriedMail): void {
  carried = mail;
}

/** What is being carried, or nothing. */
export function carriedMail(): CarriedMail | null {
  return carried;
}

/** The drag is over, dropped or not. */
export function putMailDown(): void {
  carried = null;
}
