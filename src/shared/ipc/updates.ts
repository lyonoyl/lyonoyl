import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type { HowFarDto } from "./generated/HowFarDto";
import type { InstalledDto } from "./generated/InstalledDto";
import type { OfferedDto } from "./generated/OfferedDto";
import type { WhatChangedDto } from "./generated/WhatChangedDto";

/**
 * Updates, as `commands/updates.rs` does on the other side: whether a newer version is out, bringing
 * it down and putting it in place, the notice that tells of it, and what changed in it.
 *
 * The window reaches these through the client, which passes them on whole.
 */

/**
 * Whether a newer version is out.
 *
 * `aloud` is the difference between the two ways this is asked, and it is not cosmetic. On a timer
 * it is silent: a machine that is offline answers `null`, because nobody asked and there is nothing
 * to do about it. Pressing a button passes `true`, and then a failure comes back as one — a control
 * that reports nothing is a control that looks broken.
 *
 * `null` also covers a build with no signing key, which is every build made from a plain checkout.
 */
export function lookForAnUpdate(aloud: boolean): Promise<OfferedDto | null> {
  return invoke<OfferedDto | null>("look_for_an_update", { aloud });
}

/**
 * Brings the offered version down, checks its seal, and puts it in place.
 *
 * Resolves when the application has to be restarted to use what was installed. Progress arrives
 * through {@link onUpdateComing} rather than here: a download of tens of megabytes that says
 * nothing until it finishes is a dead control.
 */
export function installTheUpdate(): Promise<InstalledDto> {
  return invoke<InstalledDto>("install_the_update");
}

/** Told how much of an update has arrived, as it arrives. */
export function onUpdateComing(
  handle: (how: HowFarDto) => void,
): Promise<() => void> {
  return listen<HowFarDto>("update:coming", (event) => handle(event.payload));
}

/**
 * Told that the download is over and the swap has started.
 *
 * A different wait from the one before it, and the one where the application is about to be
 * replaced under somebody — so it gets its own word rather than a finished bar left on screen.
 */
export function onUpdatePutting(handle: () => void): Promise<() => void> {
  return listen<null>("update:putting", () => handle());
}

/**
 * Asks the core to tell somebody outside the window that a newer version is out, where that is
 * worth it: the strip calls it when it takes a version this copy found looking on its own, with the
 * notice's words in the language this window shows. The core decides whether anybody is told, and
 * every answer is silence here.
 */
export function tellOfAnUpdate(
  version: string,
  out: string,
  install: string,
): Promise<void> {
  return invoke<void>("tell_of_an_update", { version, out, install });
}

/**
 * Told that somebody pressed Install on a notice saying a newer version is out, which the strip
 * answers as it answers its own Install. Answers with a function that stops listening.
 */
export function onInstallFromANotice(handle: () => void): Promise<() => void> {
  return listen<null>("update:install-from-a-notice", () => handle());
}

/**
 * What changed in the version now running, where nobody has read it yet.
 *
 * `null` on every ordinary start. It answers something exactly once: the first start after an
 * update this application installed itself.
 */
export function whatChanged(): Promise<WhatChangedDto | null> {
  return invoke<WhatChangedDto | null>("what_changed");
}

/**
 * Starts the application again, so the version just installed is the one running.
 *
 * Not a reload: the swap replaced the bundle on disk, and the process doing the asking is still the
 * old binary. Nothing comes back, because nothing returns.
 */
export function restartIntoTheNewVersion(): Promise<void> {
  return invoke<void>("restart_into_the_new_version");
}

/** Read, and therefore not shown again. Called by the cross that leaves the screen. */
export function changesSeen(): Promise<void> {
  return invoke<void>("changes_seen");
}
