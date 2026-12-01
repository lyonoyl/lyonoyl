import {
  useCallback,
  useEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";

/**
 * How many questions about throwing away for good are up in the window, and who listens for that.
 *
 * Kept outside any one screen because the list and the reader each ask their own, and the menu
 * bar, whose items and Undo reach past both, has to stand still under either: an item chosen behind
 * a question acts on the mail the question is about.
 */
let questionsUp = 0;
const listeners = new Set<() => void>();

function counted(by: number) {
  questionsUp += by;
  for (const listener of listeners) listener();
}

/** Whether a question about throwing away for good is up anywhere in the window. */
export function useAnyQuestionUp(): boolean {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => questionsUp > 0,
  );
}

/**
 * Asking before messages are thrown away for good, one question at a time.
 *
 * The side that asks waits on the answer, which comes once: yes, no, or no when whoever asked is
 * gone. A second question while one is up is answered no at once: the menu bar can be reached past
 * a question in the window, and a second question waiting behind the first would be a press nobody
 * saw being made. Once answered, the focus goes back to what had it when the question was asked,
 * where that is still on the screen: the list a key was pressed on goes on taking keys.
 */
export function useForGood() {
  /** How many messages the question up now is about, or nothing while none is. */
  const [asking, setAsking] = useState<number | null>(null);
  const answer = useRef<((yes: boolean) => void) | null>(null);
  const before = useRef<HTMLElement | null>(null);

  const ask = useCallback(
    (count: number) =>
      new Promise<boolean>((resolve) => {
        if (answer.current !== null) {
          resolve(false);
          return;
        }
        before.current =
          document.activeElement instanceof HTMLElement
            ? document.activeElement
            : null;
        counted(1);
        answer.current = (yes) => {
          answer.current = null;
          counted(-1);
          setAsking(null);
          resolve(yes);
        };
        setAsking(count);
      }),
    [],
  );

  const onAnswer = useCallback((yes: boolean) => answer.current?.(yes), []);

  /** Gives the focus back to what had it, once the question has gone. */
  const onClosed = useCallback(() => {
    const was = before.current;
    before.current = null;
    if (was?.isConnected) was.focus();
  }, []);

  useEffect(() => () => answer.current?.(false), []);

  return { asking, ask, onAnswer, onClosed };
}
