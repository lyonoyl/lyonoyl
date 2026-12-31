import { invoke } from "@tauri-apps/api/core";

import type { AttachingDto } from "./generated/AttachingDto";
import type { CommandError } from "./generated/CommandError";
import type { DroppedFileDto } from "./generated/DroppedFileDto";

/**
 * The files going with a message being written, as `commands/attaching.rs` holds them on the other
 * side: chosen in the system's own panel, or dropped on the message.
 *
 * The window reaches these through the client, which passes them on whole.
 */

/**
 * Asks which file to attach and keeps it until the message is sent.
 *
 * Asked for this way, this window never names the file and never sees it: the system's own panel
 * asks, and what comes back is a name, a size and the token to send it by. `null` is the person
 * closing the dialog.
 *
 * `beside` is the tokens of the files already on screen and of the message passed on in its own
 * form. A file that would make them heavier than one message may be is refused with
 * `fileTooLarge`, and nothing is kept.
 */
export function attachFile(beside: string[]): Promise<AttachingDto | null> {
  return invoke<AttachingDto | null>("attach_file", { beside });
}

/**
 * The most of a dropped file this window reads, which is more than any message may weigh: what is
 * turned away here, unread, the core would turn away as well. The limit that decides is the core's.
 */
const MOST_READ = 32 * 1024 * 1024;

/**
 * Attaches a file dropped on the message and keeps it until the message is sent, where the system
 * hands what is dropped to the page.
 *
 * The one file this window sees. Its name and its bytes go to the core, and never a path: the core
 * makes the name safe and weighs the file as `attachFile` says of `beside`. The bytes are the whole
 * body of the request, and what is said of them goes in a header, written as a form is because a
 * header holds ASCII alone.
 */
export async function attachDroppedFile(
  file: File,
  beside: string[],
): Promise<AttachingDto> {
  if (file.size > MOST_READ) throw notAttached("fileTooLarge");

  const bytes = await file.arrayBuffer().catch(() => {
    throw notAttached("fileNotRead");
  });
  const said = new URLSearchParams([
    ["name", file.name],
    ...beside.map((token) => ["beside", token]),
  ]);

  return invoke<AttachingDto>("attach_dropped_file", bytes, {
    headers: { "Dropped-File": said.toString() },
  });
}

/**
 * What was just dropped on the window, where the system hands it to the core and not to the page:
 * on Linux. Told of once, and as names, sizes and tokens: where a file lies stays in the core.
 */
export function droppedFiles(): Promise<DroppedFileDto[]> {
  return invoke<DroppedFileDto[]>("dropped_files");
}

/** Attaches a file `droppedFiles` told of, weighed as `attachFile` says of `beside`. */
export function attachDroppedByToken(
  token: string,
  beside: string[],
): Promise<AttachingDto> {
  return invoke<AttachingDto>("attach_dropped_by_token", { token, beside });
}

/** A file turned away before the core was asked, said as the core says it. */
function notAttached(code: "fileTooLarge" | "fileNotRead"): CommandError {
  return { code, message: "", path: null };
}

/** Forgets a file attached and thought better of. */
export function forgetAttachment(token: string): Promise<void> {
  return invoke("forget_attachment", { token });
}

/**
 * Whether the message says that a file goes with it, asked of one about to be sent with none.
 *
 * The core reads what the person wrote themselves, past the quotation and the signature, for the
 * words of every language the application speaks. They are written with a letter and its accent as
 * one character, and text copied from a Mac's own file names has them as two.
 */
export function mentionsAttachment(
  subject: string,
  text: string,
): Promise<boolean> {
  return invoke<boolean>("mentions_attachment", {
    subject: subject.normalize("NFC"),
    text: text.normalize("NFC"),
  });
}
