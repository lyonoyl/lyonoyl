import { useContext, useLayoutEffect, useRef } from "react";

import { FocusFallback } from "./focusFallback";
import { panelUp } from "./panelsUp";

/**
 * Holds the window covered while a panel stands over it, and answers with the ref its root takes.
 *
 * Everything else in the document is inert while the panel is up, so Tab cannot carry the focus out
 * to a window the panel covers, where the window's own keys would act on mail out of sight; and the
 * window counts the panel as covering it, so its keys and the menu bar stand still behind it
 * (`panelsUp.ts`). What had the focus before gets it back when the panel goes, if it is still there
 * to take it; if it is gone, the focus goes where the part of the window the panel was opened from
 * says (`focusFallback.ts`).
 *
 * One hook for every panel that covers the window, because they must agree: a panel that left one
 * of these out would be the door the others hold shut. `focusFirst` puts the focus where the panel
 * starts, once everything else is inert.
 */
export function useCovering(focusFirst: () => void) {
  const root = useRef<HTMLDivElement>(null);
  const first = useRef(focusFirst);
  first.current = focusFirst;
  // Read when the panel goes rather than when it came, since what stands in for the control it
  // was opened from may have changed while it was up.
  const fallback = useRef<(() => void) | null>(null);
  fallback.current = useContext(FocusFallback);

  // Before the window is drawn again, in both directions: given back a frame later, the focus
  // sat on nothing for that frame, and a key pressed in it went nowhere.
  useLayoutEffect(() => {
    const counted = panelUp();
    const before = document.activeElement;
    // Only what this panel made inert is given back: what was inert already stays so.
    const stilled = [...document.body.children].filter(
      (other): other is HTMLElement =>
        other instanceof HTMLElement &&
        other !== root.current &&
        !other.hasAttribute("inert"),
    );
    for (const other of stilled) other.setAttribute("inert", "");

    first.current();

    // The focus stays in the panel. With macOS's keyboard navigation as it ships, Tab moves only
    // between fields, so from a panel holding only buttons it finds nowhere to go and leaves the
    // focus on the page itself, outside the panel, where Escape and the panel's other keys reach
    // nobody, as measured on the window's engine with real key presses. Taken back to the panel's
    // root, the next key is the panel's again. Only from nothing: a list one of its fields opens
    // is drawn outside it, and the focus going there goes where it was sent.
    const panel = root.current;
    let landing: ReturnType<typeof setTimeout> | undefined;
    const keep = () => {
      clearTimeout(landing);
      // Once it has landed: while it leaves, the engine has not said yet where it goes.
      landing = setTimeout(() => {
        const at = document.activeElement;
        if (panel?.isConnected && (at === null || at === document.body))
          panel.focus({ preventScroll: true });
      });
    };
    panel?.addEventListener("focusout", keep);

    return () => {
      panel?.removeEventListener("focusout", keep);
      clearTimeout(landing);
      counted();
      // Given back first: an inert control does not take the focus.
      for (const other of stilled) other.removeAttribute("inert");
      if (!(before instanceof HTMLElement) || before === document.body) return;
      if (before.isConnected) before.focus();
      else fallback.current?.();
    };
  }, []);

  return root;
}
