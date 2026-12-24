import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type { PrintHeadingDto } from "./generated/PrintHeadingDto";

/**
 * Printing the message being read, as `commands/printing.rs` does on the other side, and the menu
 * bar's Print.
 *
 * The window reaches these through the client, which passes them on whole.
 */

/**
 * Opens the system's dialog for printing the body held under `body`, the name the frame fetches it
 * by, headed by `heading`.
 *
 * Resolves once the dialog is on its way: what the person does in it is the system's.
 */
export function printMessage(
  body: string,
  heading: PrintHeadingDto,
): Promise<void> {
  return invoke("print_message", { body, heading });
}

/**
 * Says whether choosing Print in the menu bar does anything now, so that it is greyed out when it
 * would not.
 */
export function setMenuPrintOffered(offered: boolean): Promise<void> {
  return invoke("set_menu_print_offered", { offered });
}

/** Hears Print chosen in the menu bar. */
export function onPrintAsked(handle: () => void): Promise<() => void> {
  return listen("print:asked", () => handle());
}
