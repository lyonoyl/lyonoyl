import {
  useContext,
  useId,
  useLayoutEffect,
  useRef,
  type ReactNode,
} from "react";
import { createPortal } from "react-dom";

import { FocusFallback } from "./focusFallback";
import { panelUp } from "./panelsUp";

/**
 * The panel over the window, drawn at the top of the document so that nothing it is asked from —
 * a scrolling column, a pane sliding in — can clip it or carry it off.
 *
 * The typing starts in its field, and what had the focus before gets it back when the panel goes,
 * if it is still there to take it; if it is gone, the focus goes where the part of the window the
 * panel was opened from says. Keys stay inside: Escape leaves, and nothing typed reaches a row or
 * a list underneath that would move on a letter or an arrow. Everything else in the document is
 * inert while the panel is up, so Tab cannot carry the focus out to a window the panel covers,
 * where the window's own keys would act on mail out of sight; and the window counts the panel as
 * covering it, so its keys and the menu bar stand still behind it (`panelsUp.ts`). A press on the
 * panel's backdrop or its text leaves the focus in the panel, where the next key is still its own.
 *
 * Escape is the panel's alone. The name field is a search field to the engine, which empties one
 * on Escape, and the name typed would go with a press that meant only to leave.
 *
 * A panel taller than the window—a folder's name made elsewhere runs to hundreds of letters, and
 * a language's sentences run longer than English—scrolls inside itself rather than past the
 * window's edges, and opens at its top, its title and first sentence in view.
 *
 * `busy` is a question already sent: Escape does nothing then, since the answer comes whether or
 * not the panel is there to show it. `describedBy` names what a screen reader says after the
 * title—what the panel is about, as its own sentences say it.
 */
export function Panel({
  title,
  describedBy,
  busy = false,
  onCancel,
  onSubmit,
  children,
}: {
  title: string;
  describedBy?: string;
  busy?: boolean;
  onCancel: () => void;
  onSubmit: () => void;
  children: ReactNode;
}) {
  const heading = useId();
  const root = useRef<HTMLDivElement>(null);
  const form = useRef<HTMLFormElement>(null);
  // Read when the panel goes rather than when it came, since what stands in for the control it
  // was opened from may have changed while it was up.
  const fallback = useRef<(() => void) | null>(null);
  fallback.current = useContext(FocusFallback);

  // Before the window is drawn again, in both directions: given back a frame later, the focus
  // sat on nothing for that frame, and a key pressed in it went nowhere. What a line already holds
  // is selected, so a name being changed is typed over rather than added to; text of several lines
  // is not, since a key pressed would take all of it, and the caret waits at its end.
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

    const field = form.current?.querySelector<
      HTMLInputElement | HTMLTextAreaElement
    >("input, textarea");
    field?.focus({ preventScroll: true });
    if (field instanceof HTMLInputElement) field.select();
    else field?.setSelectionRange(field.value.length, field.value.length);

    return () => {
      counted();
      // Given back first: an inert control does not take the focus.
      for (const other of stilled) other.removeAttribute("inert");
      if (!(before instanceof HTMLElement) || before === document.body) return;
      if (before.isConnected) before.focus();
      else fallback.current?.();
    };
  }, []);

  return createPortal(
    <div
      ref={root}
      tabIndex={-1}
      className="fixed inset-0 z-50 flex items-center justify-center bg-background/80 p-6 outline-none"
      onKeyDown={(event) => {
        event.stopPropagation();
        // Not during an input method's own composition: there Escape takes back the half-typed
        // string, and a panel closing on it loses the name typed so far. `keyCode` 229 is what
        // the engines that predate the flag report.
        if (
          event.key !== "Escape" ||
          event.nativeEvent.isComposing ||
          event.keyCode === 229
        )
          return;
        event.preventDefault();
        if (!busy) onCancel();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby={heading}
        aria-describedby={describedBy}
        className="flex max-h-full w-full max-w-sm flex-col gap-4 overflow-y-auto rounded-lg border border-border bg-background p-6 shadow-lg"
      >
        <h1
          id={heading}
          className="text-lg font-semibold tracking-tight break-words"
        >
          {title}
        </h1>
        <form
          ref={form}
          className="flex flex-col gap-4"
          onSubmit={(event) => {
            event.preventDefault();
            onSubmit();
          }}
        >
          {children}
        </form>
      </div>
    </div>,
    document.body,
  );
}
