import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
} from "react";

import { listsConversations } from "@/entities/mailbox";
import {
  archiveMessages,
  deleteMessages,
  flagMessages,
  getViewMembers,
  junkMessages,
  markMessagesRead,
  moveMessages,
  unflagConversations,
} from "@/shared/ipc/client";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";
import type { MailboxTreeDto } from "@/shared/ipc/generated/MailboxTreeDto";
import {
  addsToTheChoice,
  isPlainKey,
  marksRead,
  selectsEverything,
} from "@/shared/ui/keys";

import {
  asChosen,
  between,
  factsOf,
  lastOf,
  named,
  NONE,
  stretch,
  toggled,
  type Choice,
  type ChosenAction,
  type One,
  type Picked,
} from "./chosen";
import { refusalOf, type Filed } from "../filing/filed";
import { LIST_ID } from "../rows/rows";
import type { MessageWindows, ViewQuery } from "../useMessageWindows";

/** The list's own selection as the list last drew it, and the ways it moves. */
export interface Selection {
  /** The row selected, and the message under it inside an open conversation. */
  active: number | null;
  inside: number | null;
  /**
   * The message being read, where a row of the list shows it: what a first Cmd+click selects
   * beside the one clicked, and what a first Shift+click stretches from. Nothing while the reader
   * shows a message the rows do not, such as one a reply has since taken the place of. Asked when
   * a click needs it rather than at every draw: it is a search of the rows.
   */
  reading: () => One | null;
  /** Selects one row, which reads it. */
  moveTo: (index: number) => void;
  /** Selects nothing. */
  letGo: () => void;
  /** Moves the selection among several selected, reading nothing, and scrolls to it unless told. */
  standOn: (index: number, scroll?: boolean) => void;
  /** Moves the list's place to a row without reading it, and without changing what is selected. */
  walkTo: (index: number) => void;
  /** Stops reading, as several selected begin. */
  stopReading: () => void;
}

/** What a click held down, which is what decides what it selects. */
export interface Click {
  shiftKey: boolean;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
}

/** A list that has not drawn yet: nothing selected, and nothing to move. */
const NOTHING_DRAWN: Selection = {
  active: null,
  inside: null,
  reading: () => null,
  moveTo: () => {},
  letGo: () => {},
  standOn: () => {},
  walkTo: () => {},
  stopReading: () => {},
};

/** What each press is said as, under the list and in the reader's words. */
const FILED_AS = {
  archive: "archived",
  delete: "deleted",
  deleteForGood: "erased",
  moveTo: "moved",
  junk: "junked",
} as const;

/**
 * Several messages selected together in the list, and what is done to all of them with one press.
 *
 * A hook of its own for what it holds to: several selected are never one alone, the list's own
 * place stands on one row while they are, and nothing is read. A choice of one ends them, and the
 * last one left is read again. The list moves its place by row; this keeps which messages are
 * selected by message, since mail arriving moves every row.
 *
 * What the rows do not hold yet is asked of the core by name: selecting everything, or every row
 * between two far apart, is the members of the view as they stand when it is asked, and a press
 * made before that answer has come waits for it rather than acting on what happened to be held.
 *
 * The list fills in `selection` as it draws, and this reads it when somebody acts.
 */
export function usePicked({
  query,
  windows: {
    kept,
    rowAt,
    positionOf,
    holdsAll,
    isGone,
    showMarks,
    total,
  },
  tree,
  onFiled,
  onMarking,
  onChoose,
  askForGood,
}: {
  query: ViewQuery;
  windows: Pick<
    MessageWindows,
    | "kept"
    | "rowAt"
    | "positionOf"
    | "holdsAll"
    | "isGone"
    | "showMarks"
    | "total"
  >;
  /** The folders, which say what each control would do to the messages selected. */
  tree: MailboxTreeDto | null;
  onFiled?: (filed: Filed) => void;
  onMarking?: (
    folderId: FolderIdDto,
    read: boolean,
    written: Promise<number>,
    count?: number,
  ) => void;
  onChoose?: (choice: Choice | null) => void;
  /** Asks before throwing away for good, and answers whether to. */
  askForGood: (count: number) => Promise<boolean>;
}) {
  const selection = useRef<Selection>(NOTHING_DRAWN);
  /** Decisions read the ref; the state draws them. */
  const [picked, setPicked] = useState<Picked>(NONE);
  const pickedNow = useRef<Picked>(NONE);
  /**
   * Why the core refused the last press, or could not name every message selected; cleared by any
   * change to what is selected.
   */
  const [refused, setRefused] = useState<CommandError | null>(null);
  /**
   * Counts every choice of what is selected that a person made, so a press waiting for the members
   * of the view acts only if nothing was chosen meanwhile: chosen again, the selection it was made
   * on is not the one there is.
   */
  const chosenTimes = useRef(0);
  /** The messages of a press while the core writes it down, which the list draws faint. */
  const [writing, setWriting] = useState<ReadonlySet<string> | null>(null);
  const pick = useCallback((next: Picked, chosen = true) => {
    if (chosen) chosenTimes.current += 1;
    pickedNow.current = next;
    setPicked(next);
    setRefused(null);
  }, []);
  /** The message a stretch is measured from while several are selected. */
  const anchor = useRef<string | null>(null);
  /** The folders as they are now, which a press waiting for its members decides by. */
  const treeNow = useRef(tree);
  treeNow.current = tree;
  /**
   * The members of the view being asked for, to select from once they are named: what a press
   * waits for, and what any other choice made meanwhile cancels.
   */
  const gathering = useRef<{ done: Promise<void> } | null>(null);
  /** Whether a press is still being answered, so a second one from any control asks nothing. */
  const pressing = useRef(false);

  /** None selected together, and none being gathered: a choice of one, or of nothing, was made. */
  const drop = useCallback(() => {
    gathering.current = null;
    chosenTimes.current += 1;
    if (pickedNow.current.size > 0) pick(NONE);
  }, [pick]);

  /**
   * Asks the core for the members of the view, and selects what `choose` makes of them once they
   * come — unless something else was chosen in between, which is what the person meant instead. A
   * member the list has already taken out is no longer one.
   */
  const gather = (choose: (members: One[]) => Picked | null) => {
    const asked = {
      done: getViewMembers({ ...query, keeping: kept() }).then(
        (members) => {
          if (gathering.current !== asked) return;
          gathering.current = null;
          const next = choose(members.filter((one) => !isGone(one.messageId)));
          // The answer to the choice already made, not a choice of its own.
          if (next !== null && next.size > 1) pick(next, false);
        },
        (reason: unknown) => {
          // What the rows held stays selected: it is what the person can see, and the count the
          // pane says, beside why the core could not name the rest. A press made on the whole of
          // it is not made on this part: it is dropped, and pressed again it is made on what the
          // pane says is selected.
          if (gathering.current !== asked) return;
          gathering.current = null;
          chosenTimes.current += 1;
          setRefused(refusalOf(reason));
        },
      ),
    };
    gathering.current = asked;
  };

  /**
   * A row clicked with Cmd, or Ctrl, or Space on the row the list stands on: it joins the messages
   * selected together, or leaves them. The first one selects it with the message being read; a row
   * nothing can be done to is read, as a plain click reads it, unless several are selected, which
   * it leaves as they are.
   */
  const pickOne = (index: number) => {
    const { moveTo, letGo, standOn, stopReading } = selection.current;
    const reading = selection.current.reading();
    const one = asChosen(rowAt(index));
    let now = pickedNow.current;
    if (one === null) {
      if (now.size === 0) moveTo(index);
      return;
    }

    if (now.size === 0) {
      if (reading === null || reading.messageId === one.messageId) {
        moveTo(index);
        return;
      }
      now = new Map([[reading.messageId, reading]]);
      stopReading();
    }

    gathering.current = null;
    const next = toggled(now, one);
    if (next.size < 2) {
      const last = lastOf(next);
      const lastAt =
        last === undefined ? null : positionOf(last.messageId, last.folderId);
      if (lastAt === null) letGo();
      else moveTo(lastAt);
      return;
    }

    anchor.current = one.messageId;
    pick(next);
    // On the row clicked, which is on the screen, whether the click put it in or took it out.
    standOn(index, false);
  };

  /**
   * A row clicked with Shift, or reached with Shift and an arrow: every row from the message the
   * selection started on to this one is selected. Back on that message, it is the one read.
   */
  const stretchTo = (to: number) => {
    const { moveTo, standOn, stopReading } = selection.current;
    const reading = selection.current.reading();
    const fromId =
      pickedNow.current.size > 0
        ? anchor.current
        : (reading?.messageId ?? null);
    const from = fromId === null ? null : positionOf(fromId);
    const end = asChosen(rowAt(to));
    const start = from === null ? null : asChosen(rowAt(from));
    if (fromId === null || from === null || start === null || end === null) {
      moveTo(to);
      return;
    }

    const [first, last] = [Math.min(from, to), Math.max(from, to)];
    const held = holdsAll(first, last);
    // Every row between, where all of them are here; the two ends and what is held between them
    // until the core has named the rest.
    const next = held
      ? stretch(first, last, rowAt)
      : new Map([
          ...stretch(first, last, rowAt),
          [start.messageId, start],
          [end.messageId, end],
        ]);
    if (next.size < 2) {
      moveTo(to);
      return;
    }

    if (pickedNow.current.size === 0) stopReading();
    anchor.current = fromId;
    pick(next);
    if (held) gathering.current = null;
    else gather((members) => between(members, fromId, end.messageId));
    standOn(to);
  };

  /**
   * Every message the view holds, selected together: by Cmd+A, or Ctrl+A, and by Select All in the
   * menu. What the rows hold is selected at once and the rest once the core has named it; the list
   * stays where it is, and is not scrolled.
   */
  const selectAll = () => {
    const { active, inside, moveTo, standOn, stopReading } = selection.current;
    if (total === 0) return;
    if (total === 1) {
      moveTo(0);
      return;
    }

    const held = stretch(0, total - 1, rowAt);
    if (pickedNow.current.size === 0) stopReading();
    anchor.current = rowAt(0)?.messageId ?? anchor.current;
    if (held.size > 1) pick(held);
    if (holdsAll(0, total - 1)) gathering.current = null;
    else
      gather((members) => new Map(members.map((one) => [one.messageId, one])));
    standOn(active === null || inside !== null ? 0 : active, false);
  };

  /**
   * Changes one mark of every message of a press: only those it changes, each row at once, and
   * every one back if the writing fails.
   */
  const markPress = useCallback(
    async (
      several: Picked,
      mark: "unread" | "flagged",
      is: boolean,
      write: (changing: One[]) => Promise<unknown>,
    ) => {
      const changing = [...several.values()].filter((one) => one[mark] !== is);
      if (changing.length === 0) return;
      const ids = changing.map((one) => one.messageId);
      const changed = new Set(ids);
      const marked = (now: boolean) =>
        new Map(
          [...pickedNow.current].map(([id, one]) => [
            id,
            changed.has(id) ? { ...one, [mark]: now } : one,
          ]),
        );

      const shown = showMarks(ids, {
        [mark]: is,
        // A conversation's row is marked for any message of it, and is to say so of none.
        ...(mark === "flagged" && !is && { othersFlagged: false }),
      });
      const written = write(changing);
      if (pickedNow.current === several) pick(marked(is), false);

      try {
        await written;
        shown.written();
      } catch (reason) {
        shown.refused();
        if (pickedNow.current.size > 1) pick(marked(!is), false);
        setRefused(refusalOf(reason));
        throw reason;
      }
    },
    [showMarks, pick],
  );

  /** Marks them read, or unread, with one change to the counts of each folder. */
  const readPress = useCallback(
    (several: Picked, read: boolean) =>
      markPress(several, "unread", !read, (changing) => {
        const written = markMessagesRead(named(changing), read);
        const byFolder = new Map<FolderIdDto, number>();
        for (const one of changing) {
          byFolder.set(one.folderId, (byFolder.get(one.folderId) ?? 0) + 1);
        }
        for (const [folderId, count] of byFolder) {
          onMarking?.(folderId, read, written, count);
        }
        return written;
      }),
    [markPress, onMarking],
  );

  /**
   * Flags them, or takes the mark off their rows: where a row stands for a conversation, that is
   * taking the flag off every message it is marked for, which the core names.
   */
  const conversations = listsConversations(query.scope);
  const flagPress = useCallback(
    (several: Picked, flagged: boolean) =>
      markPress(several, "flagged", flagged, async (changing) => {
        if (flagged || !conversations) {
          await flagMessages(named(changing), flagged);
          return;
        }
        const unflagged = await unflagConversations(named(changing));
        // The lines of the others, where a conversation is open.
        const others = unflagged
          .map((one) => one.messageId)
          .filter((id) => !several.has(id));
        showMarks(others, { flagged: false }).written();
      }),
    [markPress, conversations, showMarks],
  );

  /**
   * Does to every message selected together what a key, a row's menu, the reading pane or the
   * menu bar asked, as one press, and settles once the core has written it down: the messages it
   * filed leave the list together and come back together. Waits first for the members of the view
   * still being named, so a press made in that moment is about what was selected.
   */
  const act = useCallback(
    async (asked: ChosenAction): Promise<void> => {
      // Bound to the selection it was made on: chosen again while the members were being named,
      // or while the question was up, the press is about a selection there no longer is.
      const made = chosenTimes.current;
      await gathering.current?.done;
      if (chosenTimes.current !== made || gathering.current !== null) return;
      const several = pickedNow.current;
      if (several.size < 2) return;
      if (asked.what === "markRead") {
        const read =
          asked.read ?? [...several.values()].some((one) => one.unread);
        return readPress(several, read);
      }
      if (asked.what === "flag") {
        const flagged =
          asked.flagged ?? [...several.values()].some((one) => !one.flagged);
        return flagPress(several, flagged);
      }
      // Decided again against what is selected now, which a selection still being gathered was
      // not when the control was offered: for good only where every one is in the trash, out of junk
      // where every one is in it, and a move only into a folder they could all go to.
      const facts = factsOf(treeNow.current, several.values());
      const action =
        asked.what === "throwAway" || asked.what === "deleteForGood"
          ? facts.inTrash
            ? ({ what: "deleteForGood" } as const)
            : ({ what: "delete" } as const)
          : asked.what === "junk"
            ? { ...asked, junk: asked.junk ?? !facts.inJunk }
            : asked;
      if (
        action.what === "moveTo" &&
        !facts.places?.some((place) => place.folderId === action.folderId)
      )
        return;
      if (pressing.current) return;
      pressing.current = true;

      try {
        if (
          action.what === "deleteForGood" &&
          !(await askForGood(several.size))
        )
          return;
        if (chosenTimes.current !== made) return;
        const press = named(several.values());
        setWriting(new Set(several.keys()));
        const filed = await (action.what === "archive"
          ? archiveMessages(press)
          : action.what === "delete"
            ? deleteMessages(press)
            : action.what === "deleteForGood"
              ? deleteMessages(press, true)
              : action.what === "junk"
                ? junkMessages(press, action.junk)
                : moveMessages(press, action.folderId));
        const what =
          action.what === "junk" && !action.junk
            ? "unjunked"
            : FILED_AS[action.what];
        const [first, ...others] = filed;
        if (first !== undefined) onFiled?.({ ...first, what, others });
      } catch (reason) {
        setRefused(refusalOf(reason));
        throw reason;
      } finally {
        pressing.current = false;
        setWriting(null);
      }
    },
    [readPress, flagPress, onFiled, askForGood],
  );

  /**
   * A dot clicked on a message selected with others: what the selection says of it follows, so
   * the pane and the menus offer the mark that would change something.
   */
  const followRead = useCallback(
    (ids: readonly string[], read: boolean) => {
      const now = pickedNow.current;
      if (!ids.some((id) => now.has(id))) return;
      const marked = new Set(ids);
      pick(
        new Map(
          [...now].map(([id, one]) => [
            id,
            marked.has(id) ? { ...one, unread: !read } : one,
          ]),
        ),
        false,
      );
    },
    [pick],
  );

  const facts = useMemo(() => factsOf(tree, picked.values()), [tree, picked]);
  /** The messages selected together, as the reading pane, the keys and the menus see them. */
  const choice = useMemo<Choice | null>(() => {
    if (picked.size < 2) return null;
    const chosen = [...picked.values()];
    return {
      chosen,
      unread: chosen.some((one) => one.unread),
      read: chosen.some((one) => !one.unread),
      flagged: chosen.some((one) => one.flagged),
      unflagged: chosen.some((one) => !one.flagged),
      refused,
      act,
      ...facts,
    };
  }, [picked, refused, act, facts]);

  /**
   * The keys that select several and move among them, and the keys that act on several while they
   * are selected: answered before the list's own, which see none of these, and `true` once one is.
   *
   * Cmd+A, or Ctrl+A, selects every message. Shift with an arrow stretches the selection a row at
   * a time from the message it started on, as a click with Shift does. Option, or Alt, with an
   * arrow moves the list's place a row without reading it or changing what is selected, and Space
   * puts the row there in or takes it out, as a click with Cmd does. While several are selected,
   * Delete throws them all away, and u marks them all: read while any is unread.
   */
  const answerKey = (event: KeyboardEvent<HTMLElement>): boolean => {
    if (selectsEverything(event)) {
      event.preventDefault();
      selectAll();
      return true;
    }

    const { active, inside, walkTo } = selection.current;
    const arrow = event.key === "ArrowDown" || event.key === "ArrowUp";
    const step = event.key === "ArrowDown" ? 1 : -1;
    if (
      arrow &&
      event.altKey &&
      !event.metaKey &&
      !event.ctrlKey &&
      !event.shiftKey
    ) {
      event.preventDefault();
      if (active !== null && inside === null) {
        walkTo(Math.max(0, Math.min(total - 1, active + step)));
      }
      return true;
    }

    if (arrow && event.shiftKey && isPlainKey(event)) {
      event.preventDefault();
      if (active !== null && inside === null) {
        stretchTo(Math.max(0, Math.min(total - 1, active + step)));
      }
      return true;
    }

    if (event.key === " " && isPlainKey(event) && !event.shiftKey) {
      event.preventDefault();
      if (active !== null && inside === null) pickOne(active);
      return true;
    }

    if (choice === null && gathering.current === null) return false;
    if (event.key === "Delete" || event.key === "Backspace") {
      event.preventDefault();
      act({ what: "throwAway" }).catch(() => {
        /* Said in the reading pane, which shows the selection and what the core said. */
      });
      return true;
    }
    if (marksRead(event)) {
      event.preventDefault();
      // Held down, it would mark them read and unread for as long as it is held.
      if (event.repeat) return true;
      act({ what: "markRead" }).catch(() => {
        /* Each dot is back as it was, and the pane says why. */
      });
      return true;
    }
    return false;
  };

  // Handed out once and read when the click or the key comes: every row is drawn with `choose`,
  // and a row handed a new one on every draw of the list is drawn again on every frame of a scroll.
  const latest = useRef({ pickOne, stretchTo, selectAll, answerKey });
  latest.current = { pickOne, stretchTo, selectAll, answerKey };

  /** A row clicked: with Cmd or Ctrl, with Shift, or as itself. */
  const choose = useCallback((index: number, how?: Click) => {
    if (how !== undefined && addsToTheChoice(how)) {
      latest.current.pickOne(index);
    } else if (how?.shiftKey && !how.altKey) {
      latest.current.stretchTo(index);
    } else {
      selection.current.moveTo(index);
    }
  }, []);
  const answeringKey = useCallback(
    (event: KeyboardEvent<HTMLElement>) => latest.current.answerKey(event),
    [],
  );

  // Select All in the menu bar, with the list the thing in front of the keys. The system's item
  // asks the page to select everything in it, and the page is told so from its body before it does,
  // measured on the engine; the list takes that for itself. A field, or the message's own frame, is
  // asked by its own name and keeps its own select-all.
  useEffect(() => {
    const everything = (event: Event) => {
      if (event.target !== document.body) return;
      if (document.activeElement?.id !== LIST_ID) return;
      event.preventDefault();
      latest.current.selectAll();
    };
    document.addEventListener("selectstart", everything, true);
    return () => document.removeEventListener("selectstart", everything, true);
  }, []);

  // Before the paint, so the reading pane changes in the frame the rows do; and once more as the
  // list goes, which takes what it selected with it.
  useLayoutEffect(() => {
    onChoose?.(choice);
  }, [onChoose, choice]);
  const chooseNow = useRef(onChoose);
  chooseNow.current = onChoose;
  useEffect(() => () => chooseNow.current?.(null), []);

  return {
    selection,
    picked,
    pickedNow,
    chosenTimes,
    drop,
    choose,
    answerKey: answeringKey,
    choice,
    followRead,
    writing,
  };
}
