import type { Virtualizer } from "@tanstack/react-virtual";
import { useCallback, useEffect, useRef, type MutableRefObject } from "react";

import type { LeftAt } from "@/entities/mailbox";

import { LIST_GUTTER } from "./rows/rows";

/**
 * Where the list is scrolled to: brought back once to the row the person left at the top, and told,
 * at most once a frame, as they scroll on.
 *
 * Told only once the list is back where it was left, which is the one rule here and why it is a
 * hook of its own: told before, the place written down would be the top of a list still on its way
 * back, and the next visit would open there.
 *
 * Answers with what the list calls as it scrolls.
 */
export function useScrollPlace({
  returnTo,
  ready,
  virtualizer,
  tell,
}: {
  returnTo: LeftAt | undefined;
  /** Whether the list has its first answer, which is when there is something to scroll back over. */
  ready: boolean;
  virtualizer: Virtualizer<HTMLDivElement, Element>;
  /** Says where the person is, to whoever keeps it for next time. */
  tell: MutableRefObject<() => void>;
}) {
  // Scrolled back to the row the person left at the top, once there is a list long enough to scroll,
  // with the gutter above it that the top of the list has. A list left at its top is where it
  // starts, and is not moved at all.
  const returned = useRef(returnTo === undefined);
  useEffect(() => {
    if (returned.current || !ready) return;
    returned.current = true;
    const top = returnTo?.top ?? 0;
    if (top === 0) return;
    const [offset] = virtualizer.getOffsetForIndex(top, "start") ?? [0];
    virtualizer.scrollToOffset(Math.max(0, offset - LIST_GUTTER));
    // Once, on the first answer; `returnTo` is read when the list appears and not after.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ready]);

  /** The scroll, said at most once a frame, and only once the list is back where it was left. */
  const scrolling = useRef<number | null>(null);
  const scrolled = useCallback(() => {
    if (!returned.current || scrolling.current !== null) return;
    scrolling.current = window.requestAnimationFrame(() => {
      scrolling.current = null;
      tell.current();
    });
  }, [tell]);
  useEffect(
    () => () => window.cancelAnimationFrame(scrolling.current ?? 0),
    [],
  );

  return scrolled;
}
