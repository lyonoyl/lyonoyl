import { useSyncExternalStore } from "react";

/**
 * Whether somebody has asked to see what the application is, and has not put the panel away yet.
 *
 * Asked from two places that know nothing of each other: the application menu's item on macOS,
 * heard where the panel is drawn, and the settings' button on every system. The panel is drawn once,
 * beside the shell, so the settings ask through here rather than through the shell.
 */
let asked = false;
const watchers = new Set<() => void>();

function say(now: boolean) {
  if (asked === now) return;
  asked = now;
  for (const watcher of watchers) watcher();
}

/** Asks for the panel. Asking again while it is up changes nothing. */
export function askForAbout() {
  say(true);
}

/** Puts the panel away. */
export function putAboutAway() {
  say(false);
}

/** Whether the panel is asked for, as that changes. */
export function useAboutAsked(): boolean {
  return useSyncExternalStore(
    (watcher) => {
      watchers.add(watcher);
      return () => watchers.delete(watcher);
    },
    () => asked,
  );
}
