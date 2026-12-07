import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";
import { useVirtualizer } from "@tanstack/react-virtual";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from "react";

import { listsConversations, questionKey } from "@/entities/mailbox";
import { listOf, useI18n } from "@/shared/i18n";
import { ListSaysNothing } from "./ListSaysNothing";
import type { ChosenDto } from "@/shared/ipc/generated/ChosenDto";
import { ForGood } from "@/shared/ui/ForGood";
import { addsToTheChoice } from "@/shared/ui/keys";
import { useAnyQuestionUp, useForGood } from "@/shared/ui/useForGood";
import { asChosen, type ChosenAction } from "./chosen";
import { filedTogether } from "./filed";
import { useFolders } from "./useFolders";
import { useMessageMenu } from "./useMessageMenu";
import { usePicked, type Click } from "./usePicked";
import { useRowActions } from "./useRowActions";
import { useScrollPlace } from "./useScrollPlace";
import {
  ACTS_ON_THE_CHOSEN,
  addedBy,
  firstChoice,
  itemAt,
  jumpedTo,
  nextAfterLeaving,
  placeOf,
  rowsOnScreen,
  unfoldedFrom,
  whereItCouldBe,
} from "./places";
import {
  insideId,
  LIST_GUTTER,
  LIST_ID,
  ROW_HEIGHT,
  LEAVING_MS,
  rowDates,
  rowId,
} from "./rows";

/** A list of nothing, for the rows on a screen before there is a screen. */
const LIST_SHAPE = { places: 0, height: 1, gutter: 0 };
import { InsideRow } from "./InsideRow";
import { MessageRow } from "./MessageRow";
import { rowWords } from "./rowWords";
import type { MessageListProps } from "./MessageListProps";
import { useMessageWindows } from "./useMessageWindows";


/**
 * The message list.
 *
 * Only the visible rows exist in the DOM, so a hundred thousand messages cost the same as fifty.
 * Focus stays on the list itself and the active row is named by `aria-activedescendant`: a row that
 * scrolls out is unmounted, and focus placed on it would be lost with it.
 */

export function MessageList({
  scope,
  density = "comfortable",
  unreadOnly = false,
  emptyState,
  quietWhenEmpty = false,
  onAnswered,
  onOpen,
  filed = null,
  onHolds,
  generation = 0,
  onFiled,
  returnTo,
  onPlace,
  onMarking,
  chosenElsewhere = 0,
  onChoose,
  covered = false,
  onRefused,
}: MessageListProps) {
  const { t, language, dir } = useI18n();
  const query = useMemo(() => ({ scope, unreadOnly }), [scope, unreadOnly]);
  /**
   * The message the reader shows, as far as this list knows, with the folder it is in and the
   * conversation it was chosen inside, if it was. Announced once, so a re-render does not open the
   * same one again.
   */
  const announced = useRef<string | null>(returnTo?.messageId ?? null);
  /**
   * The same, drawn: what the menu bar offers to do to it is drawn from it, and the unread view
   * goes on showing it once it is read.
   */
  const [reading, setReading] = useState(announced.current);
  const announcedIn = useRef<FolderIdDto | null>(returnTo?.folderId ?? null);
  const announcedUnder = useRef<string | null>(
    returnTo?.conversationId ?? null,
  );
  const windows = useMessageWindows(query, reading);
  const {
    total,
    opened,
    positionOfConversation,
    toggleConversation,
    notAnswering,
    status,
    error,
    rowAt,
    requestRange,
    holdsAll,
    reread,
    showGone,
    showGoneWhenRead,
    showBack,
    positionOf,
    positionsOf,
  } = windows;
  const tree = useFolders(generation);
  const forGood = useForGood();
  const questionUp = useAnyQuestionUp();
  const {
    selection,
    picked,
    pickedNow,
    drop,
    choose,
    answerKey,
    choice,
    followRead,
    writing,
  } = usePicked({
    query,
    windows,
    tree,
    onFiled,
    onMarking,
    onChoose,
    askForGood: forGood.ask,
  });
  const { toggleRead, throwAway, move, archive, tryAgain } = useRowActions({
    windows,
    tree,
    onFiled,
    onMarking,
    onRefused,
    onShownRead: followRead,
    askForGood: forGood.ask,
  });

  // What it holds, said outward whenever it changes and unsaid while it is unknown: a pane that
  // was told "nothing" during a round trip says the wrong thing for as long as the round trip
  // takes, on every folder somebody opens. Said before the frame with these rows is painted, so
  // whatever is drawn around the list from that number is drawn in the same frame: the folder for
  // sent mail takes away its own row of a message in the frame the list draws that message's copy.
  useLayoutEffect(() => {
    onHolds?.(status === "ready" ? total : null);
  }, [onHolds, status, total]);

  useEffect(() => {
    onAnswered?.(status !== "loading");
  }, [onAnswered, status]);

  // Read again when the core says the index changed, rather than built again. Building it again
  // would be simpler and would throw away the row somebody is on and the place they had scrolled
  // to — every time a background pass brought in a message, and now on every message they open.
  const firstGeneration = useRef(generation);
  useEffect(() => {
    if (generation === firstGeneration.current) return;
    reread();
  }, [generation, reread]);

  // Every word a row shows, once for the whole list rather than once a row.
  const words = useMemo(() => rowWords(t), [t]);

  const viewport = useRef<HTMLDivElement>(null);
  /**
   * The row the person chose, or none — which is where a list starts: coming into a mailbox is not
   * reading anything in it, so nothing is chosen until somebody chooses.
   */
  const [active, setActive] = useState<number | null>(null);
  /**
   * Which message of the conversation open under the selected row is selected, or none.
   *
   * Kept beside the row rather than folded into one number: a conversation opening anywhere above
   * moves every place in the list down without moving a single row, and a selection counted in
   * places would then name a different message than the one it was on.
   */
  const [inside, setInside] = useState<number | null>(null);
  /**
   * Which way the person is going through the list.
   *
   * What decides where the selection lands when the message they are on is filed away: the next
   * one the way they were already going. Going the other way would turn a pass down a folder into
   * a jump back to where they started.
   */
  const heading = useRef<"up" | "down">("down");
  /** Rows playing their way out, kept in the list until the animation has finished. */
  const [going, setGoing] = useState<ReadonlySet<string>>(new Set());
  /**
   * The wait each row on its way out is under, by message: one wait for a press, however many
   * messages it holds.
   *
   * Not one per effect: filing a second message before the first has finished sliding would then
   * cancel the first one's wait, and that row would never leave the list at all — invisible, still
   * counted, still taking its place. A row put back while it slides leaves its press's wait, which
   * takes out only the rows still under it.
   */
  const settling = useRef(new Map<string, number>());
  useEffect(
    () => () => {
      for (const wait of new Set(settling.current.values())) {
        window.clearTimeout(wait);
      }
    },
    [],
  );

  // Where each open conversation sits, and how many messages it added under it.
  const unfolded = useMemo(
    () => unfoldedFrom(opened, positionOfConversation),
    [opened, positionOfConversation],
  );

  const added = addedBy(unfolded);

  /** The messages showing under a row, and nothing where its conversation is closed. */
  const messagesUnder = useCallback(
    (index: number) => {
      const conversation = rowAt(index)?.conversationId;
      return (
        (conversation === null || conversation === undefined
          ? undefined
          : opened.get(conversation)) ?? []
      );
    },
    [rowAt, opened],
  );

  const virtualizer = useVirtualizer({
    count: total + added,
    getScrollElement: () => viewport.current,
    estimateSize: () => ROW_HEIGHT[density],
    overscan: 12,
    paddingStart: LIST_GUTTER,
    paddingEnd: LIST_GUTTER,
  });

  /**
   * The row the chosen message was last seen at. A list reading its pages again holds none of them
   * for a moment, and a message not found then is only not found yet; once the page holding this
   * row has answered without it, it has gone.
   */
  const seenAt = useRef<number | null>(returnTo?.at ?? null);
  /** How many the list held then, which says how far it can have moved since. */
  const heldThen = useRef<number | null>(returnTo?.held ?? null);
  /**
   * Where a move somebody made was going, while it is still on its way: the difference between a
   * person opening a message and the list moving under them. `null` means nobody moved. A position
   * is not an identity — mail arriving moves every row down one — so what is spent here is the
   * destination, and only by the pass that actually arrives there.
   */
  const went = useRef<{ index: number; at: number | null } | null>(null);
  /** Counts every choice, so one that moves nothing still reaches the effect that spends `went`. */
  const [choices, setChoices] = useState(0);
  /**
   * Whether the list's place has walked off the message being read, by Option and an arrow: the
   * reader goes on showing it, its row goes on being drawn chosen, and the place is drawn apart.
   */
  const walking = useRef(false);
  /**
   * The message the list's place stands on where that is not the message being read — while
   * several are selected, or while walking — followed by name as mail arriving moves every row.
   */
  const standing = useRef<string | null>(null);

  /** The rows on the screen now, read from where it is scrolled to. */
  const onScreen = useRef(() => rowsOnScreen(0, 0, LIST_SHAPE, []));
  onScreen.current = () =>
    rowsOnScreen(
      viewport.current?.scrollTop ?? 0,
      viewport.current?.clientHeight ?? 0,
      {
        places: total + added,
        height: ROW_HEIGHT[density],
        gutter: LIST_GUTTER,
      },
      unfolded,
    );

  /** Where the person is in this mailbox, said to whoever keeps it for next time. */
  const tellPlace = useRef(() => {});
  tellPlace.current = () =>
    onPlace?.({
      messageId: announced.current,
      folderId: announcedIn.current,
      conversationId: announcedUnder.current,
      at: seenAt.current,
      held: heldThen.current,
      top: onScreen.current().top,
    });

  /**
   * Nothing is read: as several messages come to be selected, and the rows the selection moves
   * over are not opened or marked read while they are; and on the way to nothing chosen at all.
   */
  const stopReading = useCallback(() => {
    went.current = null;
    walking.current = false;
    announced.current = null;
    setReading(null);
    announcedIn.current = null;
    announcedUnder.current = null;
    seenAt.current = null;
    onOpen?.(null);
    tellPlace.current();
  }, [onOpen]);

  /** Nothing chosen and nothing open, because what was open is not in this list any more. */
  const letGo = useCallback(() => {
    drop();
    standing.current = null;
    setActive(null);
    setInside(null);
    stopReading();
  }, [drop, stopReading]);

  // Each bump once, whatever else renders this again: a choice made elsewhere is let go of when it
  // is made, and a row chosen here afterwards stays chosen.
  const choiceElsewhere = useRef(chosenElsewhere);
  useEffect(() => {
    if (chosenElsewhere === choiceElsewhere.current) return;
    choiceElsewhere.current = chosenElsewhere;
    letGo();
  }, [chosenElsewhere, letGo]);

  /**
   * Where a message is shown now: its row, or its place under a conversation that is open. The
   * newest of an open conversation is shown in both, and it is found where the person is: inside,
   * when they are walking through the conversation, or they are thrown back out onto its row.
   */
  const whereIs = useCallback(
    (messageId: string, insideFirst: boolean) => {
      const row = positionOf(messageId);
      if (row !== null && !insideFirst) return { index: row, at: null };

      for (const [conversation, messages] of opened) {
        const at = messages.findIndex((one) => one.messageId === messageId);
        if (at === -1) continue;
        const index = positionOfConversation(conversation);
        if (index !== null) return { index, at };
      }
      if (row !== null) return { index: row, at: null };

      // Inside a conversation that has since closed: its row stands for it. One open and read that
      // no longer lists it says the message has left it; one still being read says nothing yet.
      const under =
        messageId === announced.current ? announcedUnder.current : null;
      const index =
        under === null || (opened.get(under)?.length ?? 0) > 0
          ? null
          : positionOfConversation(under);
      return index === null ? null : { index, at: null };
    },
    [positionOf, positionOfConversation, opened],
  );

  useEffect(() => {
    // Somebody moved, and where they went has to be announced; or nobody did, and whatever is open
    // has to be found again wherever the list has put it.
    const arrived =
      went.current !== null &&
      went.current.index === active &&
      went.current.at === inside;

    if (!arrived) {
      // The list's place, where it stands apart from what is being read: by name, the way the
      // message being read is followed below.
      if (walking.current || announced.current === null) {
        const at =
          standing.current === null ? null : positionOf(standing.current);
        if (at !== null && at !== active) setActive(at);
        return;
      }

      const found = whereIs(announced.current, inside !== null);
      if (found !== null) {
        // Followed by name, never opened again: it is already the one being read.
        seenAt.current = found.index;
        heldThen.current = total;
        if (found.index !== active) setActive(found.index);
        if (found.at !== inside) setInside(found.at);
        return;
      }

      // Not found. Gone, once every row it could have moved to has been read without it; until
      // then only not found yet, and so is one that could have moved further than is worth
      // reading to find out — the reader goes on showing it with nothing chosen.
      if (seenAt.current === null || status !== "ready") return;
      const moved = total - (heldThen.current ?? total);
      const near = whereItCouldBe(seenAt.current, moved, total);
      if (near === null) return;
      if (holdsAll(near.start, near.end)) letGo();
      else requestRange(near.start, near.end);
      return;
    }

    if (active === null) return;
    const row = rowAt(active);
    // A move to a row whose page is still on its way: announced when it arrives.
    if (row === undefined) return;

    // Standing inside a conversation, what is chosen is the message under the row rather than the
    // row: the row stands for the newest of them, and walking through them has to read each one.
    const chosen =
      inside === null ? row : (messagesUnder(active)[inside] ?? row);

    went.current = null;
    seenAt.current = active;
    heldThen.current = total;
    if (announced.current === chosen.messageId) return;

    // A message somebody went to has been read. The dot beside it is how they say otherwise, and
    // it goes on working.
    //
    // The conversation it was chosen in is kept with it, where the row stands for a conversation:
    // a reply arriving makes the row show another message, and the row still stands for this one.
    announced.current = chosen.messageId;
    setReading(chosen.messageId);
    announcedIn.current = chosen.folderId;
    announcedUnder.current =
      inside !== null || listsConversations(scope) ? row.conversationId : null;
    onOpen?.({ messageId: chosen.messageId, folderId: chosen.folderId });
    tellPlace.current();

    if (chosen.unread && chosen.folderId !== null) {
      toggleRead(chosen.messageId, chosen.folderId, true);
      // Said out loud, because nobody asked for it. The dot beside the row is the way back and it
      // goes on working, but on a message that is read it is drawn as nothing at all — a way back
      // that has to be known about is one most people do not have.
      onFiled?.({
        messageId: chosen.messageId,
        folderId: chosen.folderId,
        what: "read",
      });
    }
  }, [
    active,
    inside,
    choices,
    messagesUnder,
    rowAt,
    whereIs,
    holdsAll,
    requestRange,
    status,
    total,
    scope,
    letGo,
    onOpen,
    onFiled,
    toggleRead,
    positionOf,
  ]);

  // A conversation closes for reasons of its own: the row it hangs under was pressed, or mail
  // arrived and every open one was dropped with the epoch. What was selected inside it is then a
  // message the list does not draw, so the selection comes back out onto the row.
  useEffect(() => {
    if (
      inside !== null &&
      (active === null || inside > messagesUnder(active).length - 1)
    )
      setInside(null);
  }, [inside, active, messagesUnder]);

  // A different question is a different set of rows, and every position held here was a position
  // in the answer to the old one. The list is deliberately not remounted while somebody types —
  // that would take the scroll position and the loaded rows on every letter — so what a remount
  // would have cleared is cleared here instead.
  //
  // What is not cleared is which message is being read: the effect above follows it by name into
  // the new answer, and where it is not there nothing is chosen and the reader goes on showing it.
  // The move flag is cleared too: a message somebody never chose must not be read on the server.
  const askedBefore = useRef(questionKey(scope));
  useEffect(() => {
    const asked = questionKey(scope);
    if (asked === askedBefore.current) return;
    askedBefore.current = asked;
    went.current = null;
    seenAt.current = null;
    walking.current = false;
    standing.current = null;
    drop();
    setActive(null);
    setInside(null);
    setGoing(new Set());
    settling.current.clear();
    viewport.current?.scrollTo({ top: 0 });
  }, [scope, drop]);

  // The set can shrink under a selection nobody moved. Left alone, the selection names a row that is
  // not drawn; it lets go of the row, and the effect above finds the message again or lets it go.
  useEffect(() => {
    if (active !== null && active > total - 1) {
      went.current = null;
      setActive(null);
      setInside(null);
    }
  }, [active, total]);

  const scrolled = useScrollPlace({
    returnTo,
    ready: status === "ready",
    virtualizer,
    tell: tellPlace,
  });

  const items = virtualizer.getVirtualItems();
  // What is on screen is asked for by row of the list, not by place in it: an open conversation
  // pushes places down without adding rows, and a range in places would ask for the wrong page.
  const firstVisible =
    items.length > 0 ? itemAt(items[0].index, unfolded).index : 0;
  const lastVisible =
    items.length > 0
      ? itemAt(items[items.length - 1].index, unfolded).index
      : 0;

  // Depends on the two positions rather than on the array: the virtualizer returns a new array on
  // every render, and asking for the same range again on every frame is what makes scrolling stutter.
  useEffect(() => {
    if (total === 0) return;
    requestRange(firstVisible, lastVisible);
  }, [firstVisible, lastVisible, requestRange, total]);

  const goTo = useCallback(
    (index: number, at: number | null) => {
      if (total === 0) return;
      // One message read is the selection again, whatever was selected with it.
      drop();
      walking.current = false;
      standing.current = null;
      const clamped = Math.max(0, Math.min(index, total - 1));
      if (active !== null && clamped !== active) {
        heading.current = clamped > active ? "down" : "up";
      }
      // Said here and nowhere else: everything that calls this is somebody acting. Where the move
      // is going, not merely that there was one: a move sets two pieces of state, and the effect
      // that spends this can run between them. Counted, so it runs even where nothing moved: a
      // flag left armed is spent by whatever moves the rows next and read as an opening, and a row
      // chosen again may stand for another message than the one it shows, which this opens.
      went.current = { index: clamped, at };
      setChoices((count) => count + 1);
      setActive(clamped);
      setInside(at);
      virtualizer.scrollToIndex(
        placeOf(clamped, unfolded) + (at === null ? 0 : at + 1),
      );
    },
    [active, total, virtualizer, unfolded, drop],
  );

  /** Moving to a row of the list leaves whatever conversation was being walked through. */
  const moveTo = useCallback((index: number) => goTo(index, null), [goTo]);

  /** Moves the selection among several selected, opening nothing. */
  const standOn = useCallback(
    (index: number, scroll = true) => {
      if (active !== null && index !== active) {
        heading.current = index > active ? "down" : "up";
      }
      went.current = null;
      walking.current = false;
      standing.current = rowAt(index)?.messageId ?? null;
      setActive(index);
      setInside(null);
      if (scroll) virtualizer.scrollToIndex(placeOf(index, unfolded));
    },
    [active, virtualizer, unfolded, rowAt],
  );

  /** Moves the list's place, opening nothing and selecting nothing it did not already select. */
  const walkTo = useCallback(
    (index: number) => {
      if (pickedNow.current.size > 1) {
        standOn(index);
        return;
      }
      if (active !== null && index !== active) {
        heading.current = index > active ? "down" : "up";
      }
      went.current = null;
      walking.current = announced.current !== null;
      standing.current = rowAt(index)?.messageId ?? null;
      setActive(index);
      setInside(null);
      virtualizer.scrollToIndex(placeOf(index, unfolded));
    },
    [active, virtualizer, unfolded, rowAt, standOn, pickedNow],
  );
  selection.current = {
    active,
    inside,
    reading: () => {
      if (announced.current === null || inside !== null) return null;
      const at = positionOf(
        announced.current,
        announcedIn.current ?? undefined,
      );
      return at === null ? null : asChosen(rowAt(at));
    },
    moveTo,
    letGo,
    standOn,
    walkTo,
    stopReading,
  };

  // Everything the answer below needs, kept where changing it cannot restart the answer.
  //
  // Moving the selection is part of answering, and the selection is what these are built from — so
  // an effect that listed them would clear its own timer the moment it moved anything, and the row
  // it was seeing out would stay in the list for ever.
  const parts = useRef({
    positionsOf,
    total,
    moveTo,
    showGone,
    showBack,
    letGo,
    rowAt,
    standOn,
    walkTo,
  });
  parts.current = {
    positionsOf,
    total,
    moveTo,
    showGone,
    showBack,
    letGo,
    rowAt,
    standOn,
    walkTo,
  };
  /** Whether the place a press moved the list to is to be scrolled to once its rows have gone. */
  const following = useRef(false);

  // A filing answered once. The same copy of a message cannot be filed twice, so the message, its
  // folder and what became of it are enough to tell a new answer from a re-render.
  const acted = useRef<string | null>(null);
  useEffect(() => {
    const { positionsOf, total, moveTo, showBack, letGo } = parts.current;
    // Nothing to answer forgets the last answer: the same message filed again is a new filing.
    if (!filed) {
      acted.current = null;
      return;
    }
    const signal = `${filed.state}:${filed.messageId}:${filed.folderId ?? ""}`;
    if (acted.current === signal) return;
    acted.current = signal;

    // The way the dot does it, so the dot and the counts beside the folders move in one frame.
    if (filed.state === "unread") {
      if (filed.folderId) toggleRead(filed.messageId, filed.folderId, false);
      return;
    }

    // A press of several goes, and comes back, whole: the message it is named by, and the others.
    const together = filedTogether(
      { messageId: filed.messageId, folderId: filed.folderId },
      filed.others,
    );
    const ids = together.map((one) => one.messageId);

    if (filed.state === "back") {
      // Both halves, for each of them. A way back taken while a row was still sliding takes it out
      // of its press's wait, and out of `going`: a row left in there is painted invisible for ever.
      for (const id of ids) settling.current.delete(id);
      showBack(ids);
      const back = new Set(ids);
      setGoing((rows) => new Set([...rows].filter((id) => !back.has(id))));
      return;
    }

    // Filed, the messages selected together are selected no more where the filing took any of
    // them: what is left of a selection something else filed into is not a selection anybody made.
    // A filing of other mail -- from the reader, from a notification -- leaves it as it is.
    const several = ids.some((id) => pickedNow.current.has(id));
    if (several) drop();

    // Each one's copy in the folder it was filed from: the same message in another folder has not
    // moved.
    const positions = positionsOf(together);
    // What no loaded page holds goes as its page is read -- the trash emptied, everything selected
    // in a long folder -- rather than drawn on its way out until the server has answered.
    showGoneWhenRead(together.filter((one) => !positions.has(one.messageId)));
    if (positions.size === 0) {
      // No loaded page holds it, so there is no position to close up over. A conversation's row
      // stood in for it no longer does: it has left the conversation too.
      if (filed.messageId === announced.current) announcedUnder.current = null;
      if (several) letGo();
      return;
    }

    const leaving = [...positions.keys()];
    setGoing((rows) => new Set([...rows, ...leaving]));

    // Only when a row filed is the row somebody is on. Filing something else — from another
    // window, or with nothing chosen here at all — must not drag them off where they are. Where
    // the selection goes then: the nearest row that stays the way they were going, or the other
    // way at an end — a row the list holds and this filing does not take, since a row not held
    // after Select All is one of the press.
    //
    // At once, not when the animation ends: the message being read has to change under the finger
    // that filed this one. The rows keep their places for as long as they are on their way out.
    const places = new Set(positions.values());
    const filedIds = new Set(ids);
    const stays = (from: number) => {
      const next = nextAfterLeaving(from, total, heading.current, places);
      const row = next === null ? undefined : parts.current.rowAt(next);
      return row === undefined || filedIds.has(row.messageId) ? null : next;
    };
    const reading = announced.current;
    const placeLeaves = active !== null && places.has(active);
    /** Whether the list's place went somewhere, which is brought into view once the rows close up. */
    let moved = false;
    if (walking.current) {
      // The place walks apart from the message being read, and each answers for itself: the
      // message read is followed on, and a place that only stood on a row moves without reading.
      if (reading !== null && filedIds.has(reading)) {
        walking.current = false;
        const from = positions.get(reading) ?? active;
        const next = from === null ? null : stays(from);
        moved = next !== null;
        if (next !== null) moveTo(next);
        else letGo();
      } else if (placeLeaves) {
        const next = stays(active);
        moved = next !== null;
        if (next !== null) parts.current.walkTo(next);
      }
    } else if (pickedNow.current.size > 1) {
      // Several selected that this filing did not touch: they stay selected, and a place on a row
      // that leaves moves off it reading nothing.
      const next = placeLeaves ? stays(active) : null;
      moved = next !== null;
      if (next !== null) parts.current.standOn(next, false);
    } else {
      const next = placeLeaves ? stays(active) : null;
      moved = next !== null;
      if (next !== null) {
        moveTo(next);
      } else if (placeLeaves || several) {
        // The last messages of the folder, which leaving in the reader would show mail from a
        // folder that no longer has any, or the next is not held; or several selected, which this
        // filing has ended.
        letGo();
      }
    }

    // One wait for the press, and the rows still under it leave together when it ends.
    const wait = window.setTimeout(() => {
      const still = new Set(
        leaving.filter((id) => settling.current.get(id) === wait),
      );
      for (const id of still) settling.current.delete(id);
      if (still.size === 0) return;

      // Where they are now: rows that left before them have moved them up.
      const now = [
        ...parts.current
          .positionsOf(together.filter((one) => still.has(one.messageId)))
          .values(),
      ];
      parts.current.showGone([...still]);
      setGoing((rows) => new Set([...rows].filter((id) => !still.has(id))));

      // Every position below a row that left moves up by one, so every selection below it does
      // too — not only the one this chose. Somebody who clicked another row while these were still
      // sliding would otherwise end up further down than they picked.
      //
      // The announce effect would put that right on the next render, because it follows the
      // message rather than the number. Doing it here as well is what keeps a wrong row from being
      // drawn at all in between.
      setActive((was) =>
        was === null ? was : was - now.filter((at) => at < was).length,
      );
      // And the place a press moved the list to is brought into view: a press taller than the
      // screen closes up under it, and leaves it far above what is shown.
      if (moved) following.current = true;
    }, LEAVING_MS);
    for (const id of leaving) settling.current.set(id, wait);
    // `active` is read as it is when the filing is answered, and listing it would restart the
    // answer mid-way, which is the mistake `parts` above exists to avoid.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [filed]);

  useEffect(() => {
    if (!following.current || active === null) return;
    following.current = false;
    virtualizer.scrollToIndex(placeOf(active, unfolded));
  }, [active, total, virtualizer, unfolded]);

  /** Where the message being read is drawn: the list's place, unless the place walks apart from it. */
  const readAt = useCallback(
    (place: number) =>
      walking.current && announced.current !== null
        ? (positionOf(announced.current) ?? place)
        : place,
    [positionOf],
  );

  /**
   * A message inside an open conversation clicked: read, unless it was clicked to add to several
   * selected, which it cannot join, and which stay as they are.
   */
  const chooseInside = useCallback(
    (index: number, at: number, how?: Click) => {
      const adding =
        how !== undefined && (addsToTheChoice(how) || how.shiftKey);
      if (adding && pickedNow.current.size > 1) return;
      goTo(index, at);
    },
    [goTo, pickedNow],
  );

  const onKeyDown = useCallback(
    (event: React.KeyboardEvent<HTMLDivElement>) => {
      // Only keys pressed on the list itself. Every drawn row holds real buttons — the read dot,
      // the conversation count, "try again" — and a key pressed on one of those bubbles up to
      // here. Without this the list answered for them: Enter was cancelled and re-opened whatever
      // the selection happened to be on, and Delete threw away the selected message rather than
      // the one whose button was under the finger. That is a different message, quietly.
      if (event.target !== event.currentTarget) return;
      // Selecting several, and acting on several while they are selected.
      if (answerKey(event)) return;

      // Throwing away what is selected, by the key every system throws things away with: Delete
      // where there is one, and Backspace on a keyboard whose Delete key is that — which is what a
      // Mac has, and why both are read here rather than one being chosen by platform.
      if (event.key === "Delete" || event.key === "Backspace") {
        event.preventDefault();

        // A message inside a conversation is not thrown away from here. Filing plays a row out of
        // the list and takes it out of the count, and a message hanging under a row is neither.
        // Nor is anything thrown away when nothing is chosen, nor when the row chosen stands for
        // the message being read and shows another one: that one nobody is looking at.
        if (inside !== null || active === null) return;

        // While the place walks, on the message being read, as the menu bar does.
        const row = rowAt(readAt(active));
        if (row?.folderId == null || row.messageId !== announced.current)
          return;

        void throwAway(row.messageId, row.folderId);
        return;
      }

      // Nothing chosen yet: a key that moves chooses, starting from what is on the screen, and a
      // key that acts on what is chosen has nothing to act on.
      if (active === null) {
        const start = firstChoice(event.key, onScreen.current(), total);
        if (start !== undefined) moveTo(start);
        if (start !== undefined || ACTS_ON_THE_CHOSEN.includes(event.key))
          event.preventDefault();
        return;
      }

      const under = messagesUnder(active);

      // Marking read, without the mouse. The dot on the row does it and is now out of the tab
      // order, so without a key it would be a thing only a mouse can do — and the state it sets
      // is the one a person changes most often after opening a message.
      if (event.key === "u" || event.key === "U") {
        event.preventDefault();

        // The message being read, and never another one a row standing for it happens to show.
        const chosen = inside === null ? rowAt(readAt(active)) : under[inside];
        if (chosen?.folderId == null || chosen.messageId !== announced.current)
          return;

        // The same toggle the dot is: an unread message is marked read, a read one unread.
        toggleRead(chosen.messageId, chosen.folderId, chosen.unread);
        return;
      }

      // A choice like a click, so what it opens is marked read and remembered the same way.
      if (event.key === "Enter") {
        event.preventDefault();
        goTo(active, inside);
        return;
      }

      // Down walks into an open conversation and out of its far end, so a pass down the list reads
      // every message rather than every newest one. Up comes back the same way, and coming up onto
      // a row that is open lands on its last message instead of stepping over the whole of it.
      if (event.key === "ArrowDown") {
        event.preventDefault();
        if (inside === null) {
          if (under.length > 0) goTo(active, 0);
          else moveTo(active + 1);
        } else if (inside + 1 < under.length) {
          goTo(active, inside + 1);
        } else {
          moveTo(active + 1);
        }
        return;
      }

      if (event.key === "ArrowUp") {
        event.preventDefault();
        if (inside !== null) {
          goTo(active, inside === 0 ? null : inside - 1);
          return;
        }
        const above = active > 0 ? messagesUnder(active - 1) : [];
        if (above.length > 0) goTo(active - 1, above.length - 1);
        else moveTo(active - 1);
        return;
      }

      // Right opens the conversation under the row and steps into it, left comes back out — each
      // the other way round in a mirrored window. Neither key does anything else, as in a tree.
      if (event.key === (dir === "rtl" ? "ArrowLeft" : "ArrowRight")) {
        event.preventDefault();
        if (inside !== null) return;
        const row = rowAt(active);
        if (row === undefined || row.inConversation < 2) return;
        if (under.length > 0) goTo(active, 0);
        else if (row.conversationId !== null) {
          toggleConversation(row.conversationId, row.messageId);
        }
        return;
      }

      if (event.key === (dir === "rtl" ? "ArrowRight" : "ArrowLeft")) {
        event.preventDefault();
        if (inside !== null) {
          goTo(active, null);
          return;
        }
        const row = rowAt(active);
        if (row?.conversationId != null && under.length > 0) {
          toggleConversation(row.conversationId, row.messageId);
        }
        return;
      }

      const next = jumpedTo(event.key, active, total, {
        height: viewport.current?.clientHeight ?? 0,
        row: ROW_HEIGHT[density],
      });
      if (next === undefined) return;
      event.preventDefault();
      moveTo(next);
    },
    [
      active,
      answerKey,
      density,
      dir,
      goTo,
      inside,
      messagesUnder,
      moveTo,
      rowAt,
      readAt,
      throwAway,
      toggleConversation,
      toggleRead,
      total,
    ],
  );

  const dates = useMemo(() => rowDates(language), [language]);

  // The message being read, as its row shows it, for the menu bar's Message menu, which does to it
  // what its row's menu and the keys do; nothing while several are selected, which it acts on.
  // Found by name while the list's place walks away from it, which the reader goes on showing.
  const readingAt = walking.current
    ? reading === null
      ? null
      : positionOf(reading)
    : active;
  // Nothing for a message inside an open conversation, which the list cannot play out: the keys
  // leave it alone there too.
  const readingRow =
    readingAt === null || (inside !== null && !walking.current)
      ? undefined
      : rowAt(readingAt);
  useMessageMenu({
    choice,
    reading:
      choice === null &&
      readingRow?.folderId != null &&
      readingRow.messageId === reading
        ? { ...readingRow, folderId: readingRow.folderId }
        : null,
    tree,
    // Nothing behind a question about throwing away for good, the reader's included: an item
    // chosen past it would act on the mail the question is about.
    covered: covered || questionUp,
    onReading: (action: ChosenAction, { messageId, folderId }: ChosenDto) => {
      if (action.what === "archive") archive(messageId, folderId);
      else if (action.what === "moveTo")
        move(messageId, folderId, action.folderId);
      else if (action.what === "markRead")
        toggleRead(messageId, folderId, action.read ?? true);
      else void throwAway(messageId, folderId);
    },
  });

  /**
   * Whether the row at a place is drawn chosen: one of several selected, the one being read while
   * the list's place walks away from it, or the one selected.
   */
  const chosenAt = (index: number) =>
    picked.size > 1
      ? picked.has(rowAt(index)?.messageId ?? "")
      : walking.current
        ? (rowAt(index)?.messageId ?? null) === reading
        : index === active;
  /** Whether the list's place is drawn on a row apart from what is selected. */
  const placeDrawn = picked.size > 1 || walking.current;

  if (status === "failed" && error) {
    return <ListSaysNothing error={error} t={t} />;
  }

  if (status === "ready" && total === 0) {
    if (quietWhenEmpty) return null;

    return (
      <ListSaysNothing unreadOnly={unreadOnly} t={t}>
        {emptyState}
      </ListSaysNothing>
    );
  }

  return (
    <div className="flex min-h-0 flex-1 flex-col">
      {/* How many are selected, said aloud as it changes: Select All moves no row, and nothing
          else would tell somebody who cannot see the pane beside the list. */}
      <p aria-live="polite" className="sr-only">
        {choice === null
          ? ""
          : t("chosen.title", { count: choice.chosen.length })}
      </p>
      <ForGood
        asking={forGood.asking}
        onAnswer={forGood.onAnswer}
        onClosed={forGood.onClosed}
      />
      {/* An account whose mail could not be read is named rather than left out. A list quietly
          short of an account is a list a person trusts and should not. */}
      {notAnswering.length > 0 && (
        <p
          role="status"
          className="border-b px-3 py-2 text-xs leading-snug text-muted-foreground"
        >
          {t("list.accountNotAnswering", {
            accounts: listOf(language, notAnswering),
          })}
        </p>
      )}
      <div
        ref={viewport}
        id={LIST_ID}
        role="listbox"
        tabIndex={0}
        aria-label={t(unreadOnly ? "list.labelUnread" : "list.label")}
        aria-multiselectable="true"
        aria-activedescendant={
          total === 0 || active === null
            ? undefined
            : inside === null
              ? rowId(active)
              : insideId(active, inside)
        }
        onKeyDown={onKeyDown}
        onScroll={scrolled}
        // No frame round the column, however the focus arrived: the selected row says where a
        // person is, and the list takes the focus by itself after a message is filed away, so a
        // frame would light up the whole column at the press of a button that has nothing to do
        // with it.
        className="no-gutter min-h-0 flex-1 overflow-auto outline-none"
      >
        <div
          className="relative w-full"
          style={{ height: `${virtualizer.getTotalSize()}px` }}
        >
          {items.map((item) => {
            const { index, at } = itemAt(item.index, unfolded);
            const message =
              at === undefined ? undefined : messagesUnder(index)[at];

            // A message of an open conversation: indented under the row it belongs to, and shown
            // as itself rather than as a conversation — it is one message and stands for one.
            if (message && at !== undefined) {
              return (
                <InsideRow
                  key={`inside-${message.messageId}`}
                  index={index}
                  at={at}
                  of={
                    rowAt(index)?.inConversation ?? messagesUnder(index).length
                  }
                  offset={item.start}
                  message={message}
                  chosen={index === active && at === inside}
                  density={density}
                  dates={dates}
                  words={words}
                  onSelect={chooseInside}
                />
              );
            }

            const row = rowAt(index);
            const together =
              choice !== null && picked.has(row?.messageId ?? "")
                ? choice
                : null;
            return (
              <MessageRow
                // Keyed by the message, not by the position it happens to hold. Keyed by position,
                // a row that leaves is not a row that leaves at all: the box at that place simply
                // starts drawing the next message, and the ones below it jump a row's height in a
                // single frame. Keyed by the message, the same box stays and only its place changes
                // — which is a thing that can be moved to, over time, rather than redrawn.
                key={row?.messageId ?? `waiting-${item.index}`}
                index={index}
                of={total}
                offset={item.start}
                row={row}
                active={chosenAt(index)}
                cursor={placeDrawn && index === active}
                together={together}
                tree={tree}
                // A line is drawn between two rows, so it belongs to neither when one of them is
                // chosen: a rule running into a rounded corner is what makes a selection look like a
                // mistake. The last row has nothing under it to be separated from.
                separated={
                  !chosenAt(index) && !chosenAt(index + 1) && index < total - 1
                }
                density={density}
                dates={dates}
                onToggleRead={toggleRead}
                onArchive={archive}
                onMove={move}
                onThrowAway={throwAway}
                words={words}
                onTryAgain={tryAgain}
                onSelect={choose}
                going={going.has(row?.messageId ?? "")}
                // Being written down: a press of thousands takes the core a moment, and the rows say
                // so rather than standing as if nothing had been asked.
                faint={writing?.has(row?.messageId ?? "") ?? false}
                onUnfold={toggleConversation}
                unfolded={opened.has(row?.conversationId ?? "")}
              />
            );
          })}
        </div>
      </div>
    </div>
  );
}
