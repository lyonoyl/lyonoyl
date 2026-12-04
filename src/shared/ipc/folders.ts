import { invoke } from "@tauri-apps/api/core";

import type { FolderIdDto } from "./generated/FolderIdDto";

/**
 * Making, renaming and deleting a person's folders, as `commands/folders.rs` does on the other side.
 *
 * Each goes to the account's server first and is written down here only once the server has done
 * it, so each answers only then. A refusal says why the change was not made, or that the server
 * did not say whether it was. The window reaches these through the client, which passes them on
 * whole.
 */

/** Makes a folder in an account under the name typed. */
export function makeFolder(accountId: string, name: string): Promise<void> {
  return invoke("make_folder", { accountId, name });
}

/** Gives one of an account's folders the name typed. Everything in it stays where it is. */
export function renameFolder(
  accountId: string,
  folderId: FolderIdDto,
  name: string,
): Promise<void> {
  return invoke("rename_folder", { accountId, folderId, name });
}

/**
 * Deletes one of an account's folders from its server for good, and with it every message whose
 * only copy is in it.
 */
export function deleteFolder(
  accountId: string,
  folderId: FolderIdDto,
): Promise<void> {
  return invoke("delete_folder", { accountId, folderId });
}
