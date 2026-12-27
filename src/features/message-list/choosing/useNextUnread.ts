import { useEffect, useRef, useState, type RefObject } from "react";

import type { StoodAtDto } from "@/shared/ipc/generated/StoodAtDto";
import type { Asked } from "@/shared/ui/keys";

import type { MessageWindows, Sought } from "../useMessageWindows";

/**
 * Goes to the next unread message of the list, or to the previous one, however far it is.
 *
 * A hook of its own for what it holds to: a press goes to one message, the one the core names. It
 * is found here by its name once its row is held and its conversation is open, wherever the rows
 * have moved meanwhile; and anything the person chose in between is where they went instead.
 *
 * Answers the window's letters through `asked`, each press once, and hands back what goes there for
 * the menu bar.
 */
export function useNextUnread({
  windows: {
    findUnread,
    openAround,
    opened,
    positionOf,
    positionOfConversation,
  },
  asked,
  chosenTimes,
  stoodAt,
  goTo,
}: {
  windows: Pick<
    MessageWindows,
    | "findUnread"
    | "openAround"
    | "opened"
    | "positionOf"
    | "positionOfConversation"
  >;
  asked: Asked | null;
  /** Counts every choice a person made in the list. */
  chosenTimes: RefObject<number>;
  /** Where the person is, going down the list or `up` it, or nothing in a list with no mail. */
  stoodAt: (up: boolean) => StoodAtDto | null;
  /** Reads the row at a place, or a message of the conversation open under it. */
  goTo: (index: number, at: number | null) => void;
}): (up: boolean) => void {
  /** The message a press found, and what had been chosen when it was made. */
  const [found, setFound] = useState<(Sought & { made: number }) | null>(null);
  /** The last press, which one made before it no longer answers for. */
  const pressed = useRef<object | null>(null);

  const goOn = async (up: boolean) => {
    const from = stoodAt(up);
    if (from === null) return;
    const press = {};
    pressed.current = press;
    const made = chosenTimes.current;
    const isOver = () =>
      pressed.current !== press || chosenTimes.current !== made;

    try {
      const next = await findUnread(from, up);
      if (next === null || isOver()) return;
      await openAround(next);
      if (!isOver()) setFound({ ...next, made });
    } catch {
      /* Mail that cannot be read is said where it is missing: by the list, as its rows fail. */
    }
  };

  // Once what the press read is drawn: the place a message takes among the rows, and under them, is
  // the one the list has by then.
  useEffect(() => {
    if (found === null || found.made !== chosenTimes.current) return;
    const { messageId, conversationId } = found;
    if (conversationId === null) {
      const index = positionOf(messageId);
      if (index !== null) goTo(index, null);
      return;
    }
    const index = positionOfConversation(conversationId);
    const at = opened
      .get(conversationId)
      ?.findIndex((one) => one.messageId === messageId);
    if (index !== null && at !== undefined && at !== -1) goTo(index, at);
    // What was found is gone to once; where it is comes from the draw that holds it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [found]);

  const answered = useRef(asked);
  useEffect(() => {
    if (asked === answered.current) return;
    answered.current = asked;
    if (asked?.what === "nextUnread") void goOn(false);
    if (asked?.what === "previousUnread") void goOn(true);
    // Only a press is answered; where the person is is read as it stands then.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [asked]);

  return (up) => void goOn(up);
}
