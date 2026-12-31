import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  type FocusEvent,
  type ReactNode,
} from "react";

import { linksIn } from "@/shared/ui/links";

/**
 * The text of the message, with every address in it underlined as it is typed: it is a link when
 * the message is read here, and in most of the places it goes.
 *
 * A text field draws its text in one colour and nothing else, so the lines are drawn under it: a
 * copy of the text, laid out as the field lays it out and invisible but for the lines under its
 * addresses, behind a field with no background of its own. The copy wraps at the width the
 * field's text wraps at, which is narrower than the field by a scroll bar where a system draws
 * one, and scrolls with it. It is nobody's to read: the field is what a reader is told about.
 */
export function MarkedText({
  id,
  dir,
  disabled,
  value,
  onChange,
  onFocus,
}: {
  id: string;
  dir: "auto" | undefined;
  disabled: boolean;
  value: string;
  onChange: (value: string) => void;
  onFocus?: (event: FocusEvent<HTMLTextAreaElement>) => void;
}) {
  const field = useRef<HTMLTextAreaElement>(null);
  const copy = useRef<HTMLDivElement>(null);
  const links = useMemo(() => linksIn(value), [value]);

  const follow = useCallback(() => {
    const typed = field.current;
    const under = copy.current;
    if (typed === null || under === null) return;

    const style = window.getComputedStyle(typed);
    const borders =
      parseFloat(style.borderLeftWidth || "0") +
      parseFloat(style.borderRightWidth || "0");
    under.style.width = `${typed.clientWidth + borders}px`;
    under.scrollTop = typed.scrollTop;
    under.scrollLeft = typed.scrollLeft;
  }, []);

  // After every change of the text, before it is painted, so a line never stands where a word was.
  useLayoutEffect(follow, [follow, value]);
  useEffect(() => {
    const typed = field.current;
    if (typed === null || typeof ResizeObserver === "undefined") return;

    const watching = new ResizeObserver(follow);
    watching.observe(typed);
    return () => watching.disconnect();
  }, [follow]);

  let at = 0;
  const pieces: ReactNode[] = [];
  for (const { start, end } of links) {
    pieces.push(value.slice(at, start));
    pieces.push(
      <span
        key={start}
        data-link=""
        className="underline decoration-primary decoration-1 underline-offset-2"
      >
        {value.slice(start, end)}
      </span>,
    );
    at = end;
  }
  pieces.push(value.slice(at));

  return (
    <div className="relative min-h-48 flex-1">
      <div
        ref={copy}
        aria-hidden="true"
        dir={dir}
        className="pointer-events-none absolute start-0 top-0 h-full overflow-hidden rounded-md border border-transparent p-3 text-sm break-words whitespace-pre-wrap text-transparent"
      >
        {pieces}
        {/* A field opens a new line after a last line break; a copy without something after
            the break would not, and its lines would stand one short at the end. */}
        {"\u200B"}
      </div>
      <textarea
        ref={field}
        id={id}
        dir={dir}
        disabled={disabled}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        onFocus={onFocus}
        onScroll={follow}
        // No frame round the whole of the message while it is written: the caret says where the
        // typing goes.
        className="absolute inset-0 h-full w-full resize-none rounded-md border border-input bg-transparent p-3 text-sm outline-none"
      />
    </div>
  );
}
