import { useCallback, useRef, useState } from "react";

/**
 * A menu that opens from its own button, and from a key pressed anywhere in the window.
 *
 * A hook of its own for what it holds to: once it closes, the focus goes back to where it was when
 * the key was pressed — the list, mostly, so the next key is pressed where the last one was — and
 * to the button where the button opened it, as any menu's does.
 */
export function useMenuByKey() {
  const [open, setOpen] = useState(false);
  /** What had the focus when the key opened the menu; nothing where its button did. */
  const before = useRef<HTMLElement | null>(null);

  const openByKey = useCallback(() => {
    before.current =
      document.activeElement instanceof HTMLElement
        ? document.activeElement
        : null;
    setOpen(true);
  }, []);

  const onCloseAutoFocus = useCallback((event: Event) => {
    const was = before.current;
    before.current = null;
    if (!was?.isConnected) return;
    event.preventDefault();
    was.focus();
  }, []);

  return { open, onOpenChange: setOpen, openByKey, onCloseAutoFocus };
}
