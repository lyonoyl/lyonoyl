import { useCallback, useEffect, useRef, useState } from "react";

import { questionKey } from "@/entities/mailbox";
import {
  getConversation,
  getNextUnread,
  getViewWindow,
  isCommandError,
} from "@/shared/ipc/client";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";
import type { ListRowDto } from "@/shared/ipc/generated/ListRowDto";
import type { StoodAtDto } from "@/shared/ipc/generated/StoodAtDto";
import type { ViewScopeDto } from "@/shared/ipc/generated/ViewScopeDto";

/**
 * Loads the message list in windows, on demand.
 *
 * The list addresses rows by position, so the virtualizer can jump anywhere and this hook fetches
 * only the pages that became visible. Rows already fetched are kept until the set changes.
 */

/**
 * The messages of an open conversation, under the name the conversation keeps.
 *
 * Not under the row's position and not under the message the row shows: a reply arriving moves the
 * row and makes a different message its newest, and both of those were the thing being held on to.
 * Where the row sits is asked for when it is drawn, from the rows already loaded.
 */
export type OpenConversation = ListRowDto[];

/** Rows per request. Large enough that scrolling rarely waits, small enough to stay responsive. */
export const PAGE_SIZE = 100;

export interface ViewQuery {
  scope: ViewScopeDto;
  unreadOnly: boolean;
}

/**
 * Messages filed away in this window, by message, with the folder each was filed from: kept above
 * the lists, so a list made later -- a folder opened again -- takes out what is still on its way.
 */
export type FiledOut = Map<string, FolderIdDto | undefined>;

/** What a person changes on a message from here, as its row says it. */
const MARKS = ["unread", "flagged", "othersFlagged"] as const;
export type Marks = Pick<ListRowDto, (typeof MARKS)[number]>;

/** Marks shown on the rows ahead of the core, for whoever asked for them to say how it ended. */
export interface Shown {
  /**
   * They have been written down. Until then every answer is corrected to them: an answer the core
   * gave before the write landed says what the message was, and laid over the rows as it came it
   * would put the dot back under a message just opened. An answer asked for after this is the
   * core's word, taken as it is.
   */
  written: () => void;
  /** They have not, and each row says what it would had they never been asked for. */
  refused: () => void;
}

/** A press shown ahead of the core. */
interface Press {
  marks: Partial<Marks>;
  /**
   * The first ask whose answer is the core's word on it: `null` until it is written down, and the
   * first there can be once it is refused.
   */
  settledFrom: number | null;
}

/** Rows as the core gave them, and the ask they answered. */
interface Answer {
  rows: ListRowDto[];
  ask: number;
}

/** A message to go to, and the conversation it is inside, where the row shows another of it. */
export interface Sought {
  messageId: string;
  conversationId: string | null;
}

export interface MessageWindows {
  /** Size of the whole set, not of what is loaded. */
  total: number;
  /**
   * Accounts whose mail could not be read for the page that arrived last.
   *
   * Their mail is missing from the rows and from the total. Saying nothing would be a list quietly
   * short of an account, which is worse than a list that says which one.
   */
  notAnswering: string[];
  status: "loading" | "ready" | "failed";
  error: CommandError | null;
  /** The row at that position, or `undefined` while its page is still on the way. */
  rowAt: (index: number) => ListRowDto | undefined;
  /**
   * The messages of a conversation, once it has been opened. Empty while they are on the way.
   *
   * Kept here rather than in the list, so opening a conversation, scrolling away and coming back
   * does not ask for it again.
   */
  opened: Map<string, OpenConversation>;
  /** Where the row standing for a conversation sits, or nothing while no loaded row names it. */
  positionOfConversation: (conversationId: string) => number | null;
  /** Opens the conversation the row at `at` stands for, or closes it if it is already open. */
  toggleConversation: (conversationId: string, messageId: string) => void;
  /**
   * The first unread message past where somebody stands, down the list or `up` it, or nothing where
   * there is none. The core finds it, however far it is, and its row is held once this answers.
   * `from` says where the row it starts from is shown.
   */
  findUnread: (from: StoodAtDto, up: boolean) => Promise<Sought | null>;
  /** Opens the conversation a message is inside, and answers once the message is among its own. */
  openAround: (sought: Sought) => Promise<void>;
  /**
   * Asks for the pages covering the rows shown at `[start, end]`. Safe to call on every scroll
   * frame.
   */
  requestRange: (start: number, end: number) => void;
  /**
   * Shows messages as read or unread, or as flagged or not, without asking the core again.
   *
   * The core already answers with what a person has asked for laid over what the server knows, so
   * a reload would show the same thing — this only spares the round trip, and spares it at the one
   * moment where a delay is felt: right under the finger that just clicked.
   *
   * Every message of a press at once, which is one change to the rows rather than one for each.
   */
  showMarks: (messageIds: readonly string[], marks: Partial<Marks>) => Shown;
  /**
   * Whether every page covering these rows has come back and none is still on its way — which is
   * when a message not among them is not among them rather than not yet read.
   */
  holdsAll: (start: number, end: number) => boolean;
  /** Asks for what is held to be read again, for when the index changed under it. */
  reread: () => void;
  /** The message the unread view keeps once it is read, as each page is asked for with it. */
  kept: () => string | null;
  /**
   * Takes a message out of the list at once, before any server has been asked.
   *
   * Filing a message has to close the list up under the finger that filed it. Waiting for the
   * server would leave the message sitting there for as long as the round takes, which is the one
   * thing a person reads as "that did nothing".
   *
   * The position is remembered rather than the cache rewritten: pages are addressed by position,
   * and rewriting one would move every row of every page after it. Every message of a press at once.
   */
  showGone: (messageIds: readonly string[]) => void;
  /**
   * The same, for every message of a press wherever it is read next: each is taken out as a page
   * holding it is read, for as long as it is read on its way out. A press reaches past what the
   * list has read -- the trash emptied, everything selected in a long folder -- and a folder is
   * opened again before its server has answered; read there, a row would otherwise be drawn on its
   * way out, faint, for as long as the server takes.
   *
   * `slidOutHere` names those this list holds and slides out itself: a page read before the slide
   * ends leaves them to it, and `showGone` takes them out when it does.
   */
  showGoneWhenRead: (
    ones: readonly { messageId: string; folderId?: FolderIdDto }[],
    slidOutHere?: Iterable<string>,
  ) => void;
  /** Puts them back, for a filing that turned out not to have happened. */
  showBack: (messageIds: readonly string[]) => void;
  /** Whether a message has been taken out of the list here, and not yet out of the index. */
  isGone: (messageId: string) => boolean;
  /**
   * Where a message sits now, or `null` if no loaded page holds it. With a folder, only its copy in
   * that folder: one message can sit in several, and a filing moves the copy it was asked about.
   */
  positionOf: (messageId: string, folderId?: FolderIdDto) => number | null;
  /**
   * Where each of these messages sits now, read in one pass over what is held: a press is as many
   * messages as there are rows, and asking after each one alone is a pass for each.
   */
  positionsOf: (
    ones: readonly { messageId: string; folderId?: FolderIdDto }[],
  ) => Map<string, number>;
}

/**
 * `reading` is the message being read. The unread view goes on showing the one read last once it
 * is read, until another is read in it: asked for whenever a page is, rather than being part of
 * the query, since reading another message is not another list.
 */
export function useMessageWindows(
  query: ViewQuery,
  reading: string | null = null,
  filedOut?: FiledOut,
): MessageWindows {
  // The scope is an object rebuilt on every render; what identifies it is its contents — all of
  // them, the words being looked for included, or a search would be asked once and never again.
  const asked = questionKey(query.scope);
  const [total, setTotal] = useState(0);
  const [notAnswering, setNotAnswering] = useState<string[]>([]);
  const [opened, setOpened] = useState<Map<string, OpenConversation>>(
    new Map(),
  );
  const [status, setStatus] = useState<MessageWindows["status"]>("loading");
  const [error, setError] = useState<CommandError | null>(null);
  /** Bumped whenever loaded rows change, so the list re-renders without copying the cache. */
  const [revision, setRevision] = useState(0);

  const pages = useRef(new Map<number, ListRowDto[]>());
  /** Conversations already read, by conversation, so opening one a second time costs nothing. */
  const alreadyRead = useRef(new Map<string, ListRowDto[]>());
  /** Which conversations are open, by conversation, readable the instant a row is pressed. */
  const open = useRef(new Map<string, OpenConversation>());
  /**
   * Rows taken out of the list here and not yet out of the index, by the position they had.
   *
   * Sorted, so working out which stored row a position now stands for is a search by halving,
   * which a press of a hundred thousand rows needs as much as a press of one. Emptied when the
   * server's answer changes shape, which is the moment its own answer stops counting them.
   */
  const gone = useRef<{ at: number; messageId: string }[]>([]);
  /** The same rows by message, which answers whether one is among them without a walk. */
  const goneIds = useRef(new Set<string>());
  /** Sets the rows taken out, and the set beside them that answers by message. */
  const keepGone = useCallback((next: { at: number; messageId: string }[]) => {
    gone.current = next;
    goneIds.current = new Set(next.map((one) => one.messageId));
  }, []);
  /**
   * Messages filed away, with the folder each was filed from: each joins `gone` when a page holding
   * it is read with it on its way out. Kept above every list when the window hands it down, so a
   * list made later takes out what is still on its way; this list's own when it does not.
   */
  const goneWhenRead = useRef<FiledOut>(filedOut ?? new Map());
  /**
   * Those of them this list held when they were filed, which it slides out itself and takes out
   * through `showGone` once the slide ends. A page read while one slides leaves it to the slide:
   * taken out then, the row would vanish halfway through.
   */
  const sliding = useRef(new Set<string>());
  /** The pages on their way, each with the wait for it. */
  const inFlight = useRef(new Map<number, Promise<void>>());
  /** How many pages have been asked for, which orders an answer against a write. */
  const asks = useRef(0);
  /** The presses on each message, in the order they were made. */
  const pressed = useRef(new Map<string, Press[]>());
  /** The core's answer behind each page and each conversation held, as they are drawn. */
  const answers = useRef(new WeakMap<ListRowDto[], Answer>());
  const epoch = useRef<string | null>(null);
  /** Which set the cache belongs to. A request that returns after this changed is discarded. */
  const generation = useRef(0);
  /**
   * The message the unread view keeps once it is read, and the view it is kept in: the one read
   * last, until another is read there. Nothing read, with the reader closed or several messages
   * selected, leaves it where it is rather than taking a row from under the pointer or out of a
   * selection. Another view keeps only what is being read as it opens, and all mail keeps nothing.
   * A view is what it asks for, as `asked` is, never the object that says it.
   */
  const view = `${query.unreadOnly} ${asked}`;
  const kept = useRef<{ view: string | null; id: string | null }>({
    view: null,
    id: null,
  });
  if (kept.current.view !== view) {
    kept.current = { view, id: query.unreadOnly ? reading : null };
  } else if (query.unreadOnly && reading !== null) {
    kept.current = { view, id: reading };
  }
  const keptId = kept.current.id;

  /**
   * Settles what has been filed here against what the index now says.
   *
   * A row filed here stays in the index until the server answers, and the epoch moves for any
   * change in the folder at all — so emptying this on a changed epoch would put the row somebody
   * just archived straight back into the list, in the second before the server catches up.
   *
   * So each answer is asked about its own rows instead: a message still in them has only moved,
   * and keeps its place here under its new position; a message the answer no longer holds at the
   * place it had is one the server has dealt with, and is forgotten. Anything outside the rows this
   * answer covers is not this answer's business.
   *
   * A message that comes back with the filing stopped is shown again: the row is where its reason
   * and its Try again are, and kept out of the list it would be a filing that failed in silence.
   */
  const settle = useCallback(
    (page: number, rows: ListRowDto[]) => {
      const from = page * PAGE_SIZE;
      const to = from + rows.length;
      const held = new Map(rows.map((row, at) => [row.messageId, at]));

      // A message filed away goes as a page holding it is read, when its copy in the folder it was
      // filed from is read on its way out -- a press that reached past the pages read, or a folder
      // opened again before its server has answered. Not one that came back stopped, whose row is
      // where its reason is, nor one read with nothing on its way: the press was written before
      // the list was told of it, so that is mail come back by another way, and it is forgotten.
      const reached: { at: number; messageId: string }[] = [];
      rows.forEach((row, at) => {
        if (!goneWhenRead.current.has(row.messageId)) return;
        const folderId = goneWhenRead.current.get(row.messageId);
        if (
          folderId !== undefined &&
          row.folderId !== null &&
          row.folderId !== folderId
        )
          return;
        if (!row.leaving || row.stopped !== null) {
          goneWhenRead.current.delete(row.messageId);
        } else if (
          !goneIds.current.has(row.messageId) &&
          !sliding.current.has(row.messageId)
        ) {
          reached.push({ at: from + at, messageId: row.messageId });
        }
      });

      keepGone(
        [
          ...gone.current.flatMap((one) => {
            const at = held.get(one.messageId);
            if (at !== undefined) {
              return rows[at].stopped === null
                ? [{ at: from + at, messageId: one.messageId }]
                : [];
            }
            return one.at >= from && one.at < to ? [] : [one];
          }),
          ...reached,
        ].sort((one, other) => one.at - other.at),
      );
    },
    [keepGone],
  );

  /**
   * The rows of an answer as they are drawn: as the core gave them, with every press it does not
   * settle laid over them, a later one over an earlier. `drawn` is how they are drawn until now,
   * and a row that would say the same is that very row, so a press redraws the rows it changes and
   * no others.
   */
  const asPressed = useCallback((answer: Answer, drawn = answer.rows) => {
    const rows = answer.rows.map((given, at) => {
      let row = given;
      pressed.current.get(given.messageId)?.forEach((press) => {
        if (press.settledFrom === null || answer.ask < press.settledFrom)
          row = { ...row, ...press.marks };
      });
      return MARKS.every((mark) => row[mark] === drawn[at][mark])
        ? drawn[at]
        : row;
    });
    const next = rows.some((row, at) => row !== drawn[at]) ? rows : drawn;
    answers.current.set(next, answer);
    return next;
  }, []);

  /**
   * Reads a conversation and keeps it under the name the conversation keeps.
   *
   * Asked by the message its row shows, because that is the only way in — the conversation's own
   * name is what the answer is filed under here, not what the index is asked by.
   */
  const readConversation = useCallback(
    (conversationId: string, messageId: string) => {
      asks.current += 1;
      const ask = asks.current;
      return getConversation(messageId)
        .then((answer) => {
          const messages = asPressed({ rows: answer, ask });
          alreadyRead.current.set(conversationId, messages);
          if (!open.current.has(conversationId)) return;
          open.current.set(conversationId, messages);
          setOpened(new Map(open.current));
        })
        .catch(() => {
          // Nothing to show under a row that says it is open. Closing it again is the honest answer
          // — but one already showing its messages keeps them: a refresh that failed is not a reason
          // to take away what was read.
          if ((open.current.get(conversationId) ?? []).length > 0) return;
          open.current.delete(conversationId);
          setOpened(new Map(open.current));
        });
    },
    [asPressed],
  );

  const readPage = useCallback(
    async (page: number) => {
      const requested = generation.current;
      const known = epoch.current;
      asks.current += 1;
      const ask = asks.current;

      try {
        const window = await getViewWindow({
          scope: query.scope,
          unreadOnly: query.unreadOnly,
          keeping: kept.current.id,
          offset: page * PAGE_SIZE,
          limit: PAGE_SIZE,
        });

        // The answer describes a set the caller has already left; storing it would show one
        // folder's messages under another folder's heading.
        if (requested !== generation.current) return;

        // An answer about a set that has already moved on. This happens when a page asked for
        // before the change lands after one asked for since: storing it would put the old rows
        // back and set the epoch backwards, and nothing would ask for the good ones again.
        if (
          known !== null &&
          known !== epoch.current &&
          window.viewEpoch !== epoch.current
        ) {
          return;
        }

        // A changed epoch means rows moved. What is cached describes positions that no longer
        // hold, so it is dropped and the visible range is asked for again.
        //
        // What is open is not dropped with it. A conversation is held by its own name, which the
        // rows carry and which surviving mail does not change — so a reply arriving redraws the
        // conversation it landed in instead of closing every conversation on the screen. What was
        // read of each is kept too: the rows say how many messages each conversation holds now, and
        // only one whose count has moved is asked for again.
        if (epoch.current !== null && epoch.current !== window.viewEpoch) {
          pages.current.clear();
        }
        epoch.current = window.viewEpoch;

        const rows = asPressed({ rows: window.rows, ask });
        pages.current.set(page, rows);

        // A conversation open on the screen whose row now counts a different number of messages
        // has gained or lost one, and what is showing under it is an answer out of date. That one
        // is read again and the others are left alone — a hundred accounts moving their epochs
        // between them must not turn every arrival into a question about every open conversation.
        for (const row of rows) {
          const conversation = row.conversationId;
          if (conversation === null) continue;
          const showing = open.current.get(conversation);
          if (!showing?.length || showing.length === row.inConversation)
            continue;
          void readConversation(conversation, row.messageId);
        }

        settle(page, rows);
        setTotal(window.total);
        setNotAnswering(window.notAnswering);
        setStatus("ready");
        setError(null);
      } catch (reason: unknown) {
        if (requested !== generation.current) return;
        setStatus("failed");
        setError(
          isCommandError(reason)
            ? reason
            : { code: "internal", message: "", path: null },
        );
      }
    },
    [asked, query.unreadOnly, settle, readConversation, asPressed],
  );

  /**
   * Reads a page, unless it is held already or on its way, and settles once it has been: held, or
   * refused, or an answer to a question nobody asks any more.
   */
  const loadPage = useCallback(
    (page: number, again = false): Promise<void> => {
      const onItsWay = inFlight.current.get(page);
      if (onItsWay !== undefined) return onItsWay;
      if (pages.current.has(page) && !again) return Promise.resolve();

      const requested = generation.current;
      const reading = readPage(page).then(() => {
        if (requested !== generation.current) return;
        inFlight.current.delete(page);
        setRevision((value) => value + 1);
      });
      inFlight.current.set(page, reading);
      return reading;
    },
    [readPage],
  );

  // A different query is a different set: nothing cached applies to it.
  useEffect(() => {
    generation.current += 1;
    pages.current.clear();
    alreadyRead.current.clear();
    open.current.clear();
    setOpened(new Map());
    keepGone([]);
    sliding.current.clear();
    inFlight.current.clear();
    pressed.current.clear();
    epoch.current = null;
    setStatus("loading");
    setRevision((value) => value + 1);
    void loadPage(0);
  }, [loadPage]);

  /**
   * The stored position a shown position stands for.
   *
   * Every row taken out at or before it moves it on by one, which is the same arithmetic as
   * closing a gap in an array — done here rather than in the pages, because a page is addressed by
   * where it starts and rewriting one would move every page after it.
   */
  const storedAt = useCallback((shown: number) => {
    /** How many rows taken out are at or before a stored place. */
    const takenUpTo = (stored: number) => {
      let [low, high] = [0, gone.current.length];
      while (low < high) {
        const middle = (low + high) >> 1;
        if (gone.current[middle].at <= stored) low = middle + 1;
        else high = middle;
      }
      return low;
    };
    // The fewest rows taken out such that the stored place they move it to has no more than that
    // many at or before it: where a walk along them, one row on for each, would stop.
    let [low, high] = [0, gone.current.length];
    while (low < high) {
      const middle = (low + high) >> 1;
      if (takenUpTo(shown + middle) <= middle) high = middle;
      else low = middle + 1;
    }
    return shown + low;
  }, []);

  // Pages are where rows are stored, and a row taken out here moves every row after it up a place
  // without moving it out of its page: asked by where it is shown, a list a long press has closed
  // up would ask for pages above the rows on the screen, and draw those as loading for ever.
  const requestRange = useCallback(
    (start: number, end: number) => {
      const firstPage = Math.max(0, Math.floor(storedAt(start) / PAGE_SIZE));
      const lastPage = Math.floor(storedAt(Math.max(start, end)) / PAGE_SIZE);
      for (let page = firstPage; page <= lastPage; page += 1) {
        void loadPage(page);
      }
    },
    [loadPage, storedAt],
  );

  const rowAt = useCallback(
    (index: number) => {
      // `revision` is a dependency so that callers re-render when a page arrives.
      void revision;
      const stored = storedAt(index);
      return pages.current.get(Math.floor(stored / PAGE_SIZE))?.[
        stored % PAGE_SIZE
      ];
    },
    [revision, storedAt],
  );

  /**
   * Reads the pages already held again, because something changed in the index behind them.
   *
   * Held rather than dropped first: dropping them would empty the list for as long as the answer
   * takes, and what a person is looking at would turn to placeholders under them. What the answer
   * carries is the epoch, and a changed epoch is what clears the cache — so a pass that changed
   * nothing here costs a read and nothing else.
   */
  const reread = useCallback(() => {
    const held = [...pages.current.keys()];

    // Nothing held means the first read never landed — a failed one, or one still on the wire.
    // Re-reading nothing would leave the failure on screen for the rest of the session.
    if (held.length === 0) {
      void loadPage(0, true);
      return;
    }

    for (const page of held) {
      void loadPage(page, true);
    }
  }, [loadPage]);

  // Once another message is read in the same view, the one before is read mail it no longer keeps,
  // and the pages are read again without it rather than at the next change. A view that changed
  // reads its pages afresh anyway.
  const keptLast = useRef({ view, id: keptId });
  useEffect(() => {
    const before = keptLast.current;
    keptLast.current = { view, id: keptId };
    if (before.view !== view || before.id === null || keptId === null) return;
    if (before.id !== keptId) reread();
  }, [view, keptId, reread]);
  const keptNow = useCallback(() => kept.current.id, []);

  /** Where a stored row is shown: every row taken out at or before it moves it up a place. */
  const shownAt = useCallback((stored: number) => {
    let [low, high] = [0, gone.current.length];
    while (low < high) {
      const middle = (low + high) >> 1;
      if (gone.current[middle].at <= stored) low = middle + 1;
      else high = middle;
    }
    return stored - low;
  }, []);

  /**
   * Where the first row answering to `is` sits among the rows that are shown: a row taken out is
   * shown nowhere, and the place it would name is the row above it.
   */
  const positionWhere = useCallback(
    (is: (row: ListRowDto) => boolean) => {
      for (const [page, rows] of pages.current) {
        const at = rows.findIndex(
          (row) => !goneIds.current.has(row.messageId) && is(row),
        );
        if (at === -1) continue;
        return shownAt(page * PAGE_SIZE + at);
      }

      return null;
    },
    [shownAt],
  );

  /** Where a message sits among the rows that are shown, counting the ones already taken out. */
  const positionOf = useCallback(
    (messageId: string, folderId?: FolderIdDto) => {
      // `revision` is a dependency so that callers re-render when a page arrives.
      void revision;
      // A row that names no folder of its own, a conversation's, stands for its messages wherever
      // they sit.
      return positionWhere(
        (row) =>
          row.messageId === messageId &&
          (folderId === undefined ||
            row.folderId === null ||
            row.folderId === folderId),
      );
    },
    [revision, positionWhere],
  );

  /**
   * Where the row standing for a conversation sits, or nothing while no loaded row names it.
   *
   * Asked on every draw rather than remembered: a position is not a name. Mail arriving moves every
   * row under it, filing one here closes the gap, and a conversation held by the place it had
   * would draw its messages under whatever moved into that place.
   */
  const positionOfConversation = useCallback(
    (conversationId: string) => {
      void revision;
      return positionWhere((row) => row.conversationId === conversationId);
    },
    [revision, positionWhere],
  );

  const positionsOf = useCallback(
    (ones: readonly { messageId: string; folderId?: FolderIdDto }[]) => {
      // `revision` is a dependency so that callers re-render when a page arrives.
      void revision;
      const wanted = new Map(ones.map((one) => [one.messageId, one.folderId]));
      const found = new Map<string, number>();
      for (const [page, rows] of pages.current) {
        rows.forEach((row, at) => {
          if (found.has(row.messageId) || !wanted.has(row.messageId)) return;
          const folderId = wanted.get(row.messageId);
          if (
            folderId !== undefined &&
            row.folderId !== null &&
            row.folderId !== folderId
          )
            return;
          found.set(row.messageId, shownAt(page * PAGE_SIZE + at));
        });
      }
      return found;
    },
    [revision, shownAt],
  );

  const showGone = useCallback(
    (messageIds: readonly string[]) => {
      for (const messageId of messageIds) sliding.current.delete(messageId);
      const already = new Set(gone.current.map((one) => one.messageId));
      const leaving = new Set(messageIds.filter((id) => !already.has(id)));
      if (leaving.size === 0) return;

      const taken: { at: number; messageId: string }[] = [];
      for (const [page, rows] of pages.current) {
        rows.forEach((row, at) => {
          if (!leaving.has(row.messageId)) return;
          leaving.delete(row.messageId);
          taken.push({ at: page * PAGE_SIZE + at, messageId: row.messageId });
        });
      }
      if (taken.length === 0) return;

      keepGone(
        [...gone.current, ...taken].sort((one, other) => one.at - other.at),
      );
      setRevision((value) => value + 1);
    },
    [keepGone],
  );

  const showGoneWhenRead = useCallback(
    (
      ones: readonly { messageId: string; folderId?: FolderIdDto }[],
      slidOutHere: Iterable<string> = [],
    ) => {
      for (const one of ones)
        goneWhenRead.current.set(one.messageId, one.folderId);
      for (const messageId of slidOutHere) sliding.current.add(messageId);
    },
    [],
  );

  const showBack = useCallback(
    (messageIds: readonly string[]) => {
      for (const messageId of messageIds) {
        goneWhenRead.current.delete(messageId);
        sliding.current.delete(messageId);
      }
      const coming = new Set(messageIds);
      const left = gone.current.filter((one) => !coming.has(one.messageId));
      if (left.length === gone.current.length) return;

      keepGone(left);
      setRevision((value) => value + 1);
    },
    [keepGone],
  );

  const isGone = useCallback(
    (messageId: string) => goneIds.current.has(messageId),
    [],
  );

  /** Draws these messages again wherever they are held, as the presses on them now have them. */
  const redraw = useCallback(
    (messageIds: ReadonlySet<string>) => {
      const again = (drawn: ListRowDto[]) => {
        const answer = answers.current.get(drawn);
        return answer !== undefined &&
          drawn.some((row) => messageIds.has(row.messageId))
          ? asPressed(answer, drawn)
          : drawn;
      };
      for (const [page, rows] of pages.current) {
        pages.current.set(page, again(rows));
      }

      // And wherever it hangs under a conversation. A message opened inside one is drawn from what
      // was read of that conversation, not from a page, and its dot goes there too or it stays
      // until the conversation is read again.
      for (const [conversation, messages] of alreadyRead.current) {
        alreadyRead.current.set(conversation, again(messages));
      }
      let opening = false;
      for (const [conversation, messages] of open.current) {
        const next = again(messages);
        if (next === messages) continue;
        open.current.set(conversation, next);
        opening = true;
      }
      if (opening) setOpened(new Map(open.current));

      setRevision((value) => value + 1);
    },
    [asPressed],
  );

  const showMarks = useCallback(
    (messageIds: readonly string[], marks: Partial<Marks>): Shown => {
      const press: Press = { marks, settledFrom: null };
      const marking = new Set(messageIds);
      for (const messageId of marking) {
        const before = pressed.current.get(messageId);
        if (before === undefined) pressed.current.set(messageId, [press]);
        else before.push(press);
      }
      redraw(marking);

      return {
        written: () => {
          press.settledFrom = asks.current + 1;
        },
        refused: () => {
          press.settledFrom = 0;
          redraw(marking);
        },
      };
    },
    [redraw],
  );

  const holdsAll = useCallback(
    (start: number, end: number) => {
      void revision;
      for (
        let page = Math.floor(storedAt(start) / PAGE_SIZE);
        page <= Math.floor(storedAt(end) / PAGE_SIZE);
        page += 1
      ) {
        if (!pages.current.has(page) || inFlight.current.has(page))
          return false;
      }
      return true;
    },
    [revision, storedAt],
  );

  /**
   * Opens a conversation, and settles once its messages are here or could not be read.
   *
   * The messages are asked for once and kept: a conversation opened, scrolled past and come back to
   * is the same conversation, and asking again would redraw rows that never changed.
   */
  const openConversation = useCallback(
    async (conversationId: string, messageId: string) => {
      // A conversation read once opens again with no wait and no flicker: it is shown from what is
      // remembered, and the fresh answer replaces it when it lands. Opened holding nothing when
      // there is nothing remembered — the row still turns the moment it is pressed.
      const remembered = alreadyRead.current.get(conversationId);
      open.current.set(conversationId, remembered ?? []);
      setOpened(new Map(open.current));

      if (remembered === undefined)
        await readConversation(conversationId, messageId);
    },
    [readConversation],
  );

  /** Opens a conversation, or closes one that is open. */
  const toggleConversation = useCallback(
    (conversationId: string, messageId: string) => {
      // Whether it is open is read from the ref rather than from inside the state update: React
      // runs that update later, and by then this has already had to decide whether to ask.
      if (!open.current.has(conversationId)) {
        void openConversation(conversationId, messageId);
        return;
      }
      open.current.delete(conversationId);
      setOpened(new Map(open.current));
    },
    [openConversation],
  );

  /** The row a message to go to is on, or under, among the rows held. */
  const rowOf = useCallback(
    ({ messageId, conversationId }: Sought) =>
      [...pages.current.values()]
        .flat()
        .find((row) =>
          conversationId === null
            ? row.messageId === messageId
            : row.conversationId === conversationId,
        ),
    [],
  );

  const findUnread = useCallback(
    async (from: StoodAtDto, up: boolean) => {
      const requested = generation.current;
      const next = await getNextUnread({
        scope: query.scope,
        unreadOnly: query.unreadOnly,
        keeping: kept.current.id,
        from: { ...from, row: storedAt(from.row) },
        up,
      });
      // Another view by now, whose pages are not this one's to read.
      if (next === null || requested !== generation.current) return null;

      // Past the pages held, or on one held as it was before the message came.
      if (rowOf(next) === undefined)
        await loadPage(Math.floor(next.row / PAGE_SIZE), true);
      return next;
    },
    [asked, query.unreadOnly, storedAt, rowOf, loadPage],
  );

  const openAround = useCallback(
    async (sought: Sought) => {
      const { messageId, conversationId } = sought;
      const row = rowOf(sought);
      if (conversationId === null || row === undefined) return;

      if (!open.current.has(conversationId))
        await openConversation(conversationId, row.messageId);
      // Still being read for whoever opened it, or read before this message came.
      const messages = open.current.get(conversationId);
      if (!messages?.some((one) => one.messageId === messageId))
        await readConversation(conversationId, row.messageId);
    },
    [rowOf, openConversation, readConversation],
  );

  return {
    // What is shown is what the index holds, less what has just been filed out of it.
    total: Math.max(0, total - gone.current.length),
    opened,
    positionOfConversation,
    toggleConversation,
    findUnread,
    openAround,
    notAnswering,
    status,
    error,
    rowAt,
    requestRange,
    showMarks,
    holdsAll,
    reread,
    kept: keptNow,
    showGone,
    showGoneWhenRead,
    showBack,
    isGone,
    positionOf,
    positionsOf,
  };
}
