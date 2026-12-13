import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type { AboutDto } from "./generated/AboutDto";
import type { ProjectPageDto } from "./generated/ProjectPageDto";

/**
 * What the About panel says about this copy, and the project's pages it opens, as
 * `commands/about.rs` does on the other side.
 *
 * The window names a page and the core knows its address, so this window names nothing to open.
 * The window reaches these through the client, which passes them on whole.
 */

/** This copy's version, the chip it was built for, and whether it updates itself. */
export function aboutThisCopy(): Promise<AboutDto> {
  return invoke<AboutDto>("about_this_copy");
}

/** Opens one of the project's pages in the system's browser. */
export function openTheProjectPage(page: ProjectPageDto): Promise<void> {
  return invoke("open_the_project_page", { page });
}

/**
 * Called when the application menu's item saying what the application is is chosen. Answers with a
 * function that stops listening.
 */
export function onOpenAbout(handle: () => void): Promise<() => void> {
  return listen("about:open", () => handle());
}
