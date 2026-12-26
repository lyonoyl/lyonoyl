import { useEffect } from "react";

import { printsTheWindow } from "@/shared/ui/keys";

/**
 * Keeps the key every application prints with from printing the window itself.
 *
 * On Windows the web view prints the page it holds when Ctrl+P or Ctrl+Shift+P reaches it, and the
 * page it holds is this window: its lists, its panes and its buttons. The reading pane prints the
 * message being read at Ctrl+P while there is one and nothing covers it; everywhere else the key
 * does nothing, as it does on macOS, where the menu bar's Print is greyed out then.
 *
 * Renders nothing.
 */
export function PrintKey() {
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      if (printsTheWindow(event)) event.preventDefault();
    };
    window.addEventListener("keydown", press);
    return () => window.removeEventListener("keydown", press);
  }, []);

  return null;
}
