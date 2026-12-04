import { useSyncExternalStore } from "react";

/**
 * How many panels are up over the window, and who listens for that.
 *
 * A panel says it is the only thing on the screen, so the window behind it stands still while one
 * is up: its keys, and the menu bar's items and Undo. The panel keeps the keys typed in it, but a
 * key that reached the window would act on mail nobody sees — `c` opening a message to write
 * under the panel, Cmd+Z putting one back. Kept outside any one panel because the sidebar and the
 * composer each open their own, and the window reads them all as one.
 */
let panelsUp = 0;
const listeners = new Set<() => void>();

function counted(by: number) {
  panelsUp += by;
  for (const listener of listeners) listener();
}

/** Counts a panel as up, and answers with what counts it down again. */
export function panelUp(): () => void {
  counted(1);
  return () => counted(-1);
}

/** Whether a panel is up anywhere in the window. */
export function useAnyPanelUp(): boolean {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => panelsUp > 0,
  );
}
