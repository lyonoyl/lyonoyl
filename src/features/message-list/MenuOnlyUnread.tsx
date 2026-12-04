import { useEffect, useLayoutEffect, useRef } from "react";

import { onOnlyUnreadAsked, setMenuOnlyUnread } from "@/shared/ipc/client";

/** How many are drawn: one with the list, for a moment two when one takes another's place. */
let drawn = 0;

/**
 * The View menu's Only Unread Messages, kept in step with the list.
 *
 * Checked while the list shows only unread mail, and chosen it shows the other, as the control at
 * the foot of the list does. Greyed where choosing it would change nothing anybody sees, as the
 * Message menu's items are: under a panel or a question, which the list behind stays still for,
 * and wherever the list is not drawn — a screen in front of it, or no mailbox to show — since
 * this goes with the list and nothing is left to hear it. Windows and Linux have no menu bar, and
 * nothing is heard there.
 *
 * Renders nothing.
 */
export function MenuOnlyUnread({
  on,
  offered,
  onToggle,
}: {
  /** Whether the list shows only unread mail. */
  on: boolean;
  /** Whether choosing it does anything now: the list is drawn, and nothing covers it. */
  offered: boolean;
  /** Shows the other of all mail and unread mail alone. */
  onToggle: () => void;
}) {
  useEffect(() => {
    void setMenuOnlyUnread(on, offered).catch(() => {
      /* Not told, the item stays as it was until the next change; the control shows what is. */
    });
  }, [on, offered]);

  /** What is true when it is chosen, rather than when the listener was put in place. */
  const now = useRef({ on, offered, onToggle });
  useLayoutEffect(() => {
    now.current = { on, offered, onToggle };
  });

  // Greyed once the list has gone, which takes this with it, unless another has been drawn in its
  // place by then, as the development build's strict mode does at once: the core may hear the two
  // in either order, and greyed last would leave it greyed over a list.
  useEffect(() => {
    drawn += 1;
    return () => {
      drawn -= 1;
      queueMicrotask(() => {
        if (drawn > 0) return;
        void setMenuOnlyUnread(now.current.on, false).catch(() => {
          /* Not told, the item stays offered and its choosing goes unheard. */
        });
      });
    };
  }, []);

  useEffect(() => {
    let stopListening: (() => void) | null = null;
    let listening = true;

    // Chosen as it was greyed, a moment before the menu heard, it does nothing: what is behind a
    // panel stays as it is.
    void onOnlyUnreadAsked(() => {
      if (now.current.offered) now.current.onToggle();
    })
      .then((stop) => {
        if (listening) stopListening = stop;
        else stop();
      })
      .catch(() => {
        /* The menu cannot reach this window; the control at the foot of the list still does it. */
      });

    return () => {
      listening = false;
      stopListening?.();
    };
  }, []);

  return null;
}
