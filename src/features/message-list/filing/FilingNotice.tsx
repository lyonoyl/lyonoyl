import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type MutableRefObject,
} from "react";

import { folderName } from "@/entities/folder";
import { describeError, type Translator } from "@/shared/i18n";
import { getMailboxTree, undoAction, undoActions } from "@/shared/ipc/client";
import type { ChosenDto } from "@/shared/ipc/generated/ChosenDto";

import { Countdown } from "./Countdown";
import { filedTogether, isRefused, type Notice, type PutAway } from "./filed";

/** How long it stays before it takes itself away, in milliseconds. */
export const NOTICE_MS = 5000;

/** How long it takes to arrive and to go, in milliseconds. */
const MOVING_MS = 200;

/** What one message filed is said as. */
const ONE = {
  archived: "list.archived",
  deleted: "list.deleted",
  erased: "list.erased",
  junked: "list.junked",
  moved: "list.moved",
  read: "list.markedRead",
  unjunked: "list.unjunked",
} as const;

/** What a press of several is said as, counted: in some languages the line for one is singular. */
const SEVERAL = {
  archived: "list.archivedSeveral",
  deleted: "list.deletedSeveral",
  erased: "list.erasedSeveral",
  junked: "list.junkedSeveral",
  moved: "list.movedSeveral",
  unjunked: "list.unjunkedSeveral",
} as const;

/** Whether the line offers nothing, and so is done with once it is taken out of the tree. */
function offersNothing(filed: Notice | null): boolean {
  return (
    filed === "forGood" ||
    (filed !== null && (isRefused(filed) || filed.what === "erased"))
  );
}

/**
 * What just happened to a message, said under the list it happened in.
 *
 * Under the list rather than on the message: by the time this is read the reader has moved on to
 * the next one, and a line there would be about mail nobody is looking at any more.
 *
 * It takes itself away. An offer that has to be dismissed is one more thing to do about a message
 * somebody has already finished with.
 */
export function FilingNotice({
  filed,
  takeBackAsked = 0,
  inFlight,
  onTakenBack,
  onGone,
  onUnreadAgain,
  t,
}: {
  /**
   * What the line is about: the message just filed, what the key has asked for back since, or a
   * press the core refused.
   */
  filed: Notice | null;
  /**
   * Bumped when the key asks for what this is about back, which is answered here exactly as the
   * button is. A line the key raised is not drawn until the answer has come: until then it would
   * say the message was put away, the opposite of what was asked, and the answer is all there is to
   * say.
   */
  takeBackAsked?: number;
  /**
   * The line whose way back is still being answered, held by whoever shows this so it outlives
   * the line: a screen opened while the answer is on its way takes the line out of the tree, and
   * the line drawn after it closed must not ask a second time. Kept here when nobody holds it.
   */
  inFlight?: MutableRefObject<PutAway | null>;
  /**
   * Told when the message is back where it was, so the list can show it again, and whether this
   * line goes on to say more: where it went back to, on the line the key raised, or how many of a
   * press could not be put back. A line that says more goes by itself, as any line does. A press of
   * several is told by the message it is named by, with the ones coming back.
   */
  onTakenBack: (
    messageId: string,
    sayingMore: boolean,
    back?: ChosenDto[],
  ) => void;
  /**
   * Told once this is off the screen.
   *
   * The caller holds what was filed, and without this it holds it for ever: what it thinks is "a
   * notice is showing" stays true long after the notice went, and anything else that wanted the
   * same corner never got it.
   */
  onGone?: () => void;
  /**
   * Told when a message marked read is to be unread again, which the list then marks.
   *
   * Not marked here. The list marks a message the way its dot does — the dot and the counts beside
   * the folders move in one frame, and back if the write fails. Marked from here, the counts would
   * follow the core's word while the dot waited for the list to read itself again.
   */
  onUnreadAgain?: (messageId: string, folderId: FolderIdDto) => void;
  t: Translator;
}) {
  /**
   * `asking` is a line the key raised, drawn as nothing while its answer is on its way, and `back`
   * is that line once the message is back, saying where.
   */
  const [answered, setAnswered] = useState<
    "offered" | "asking" | "tooLate" | "gone" | "back"
  >("offered");
  /** The folder the message went back to, as the sidebar names it, for a line that says so. */
  const [backIn, setBackIn] = useState<string | null>(null);
  /** How many of a press of several came back, for a line that says so. */
  const [backCount, setBackCount] = useState(0);
  /** How many of a press of several nothing could bring back, for a line that says so. */
  const [notBack, setNotBack] = useState(0);
  /** Whole seconds left, which is what the ring drains by and what the circle says. */
  const [left, setLeft] = useState(NOTICE_MS / 1000);
  /**
   * On its way out, and still on screen while it goes.
   *
   * Read from the clock rather than kept beside it. Kept, it would be a second thing to set -- and
   * setting it changes what the effect that has just scheduled the going depends on, so the cleanup
   * would cancel the timer that same effect started a moment before, and it would never go.
   */
  const leaving = left <= 0;
  /** Not on screen yet, so not counting down either. */
  const quiet = answered === "asking";

  /** Whether somebody is looking at this offer right now, by pointer or by focus. */
  const [held, setHeld] = useState(false);
  /**
   * Whether the way back asked for here is still being answered: the clock waits for it, or the
   * line would go before it could say what came back.
   */
  const [answering, setAnswering] = useState(false);

  /**
   * The line being drawn, so an answer that comes once another line has taken its place is not
   * drawn over that one.
   */
  const about = useRef(filed);
  /**
   * What the key had asked when this line came, which tells a press that raised it from one made
   * while it showed.
   */
  const cameWith = useRef(takeBackAsked);
  /** What the key had asked the last time this looked, so each press is answered once. */
  const askedBefore = useRef(takeBackAsked);
  /**
   * The line whose way back is still being answered, so a second press about it asks nothing. One
   * line's, so an answer that never comes holds back no other line's way back.
   */
  const ownInFlight = useRef<PutAway | null>(null);
  const asking = inFlight ?? ownInFlight;
  /** What the line has come to, and whom to tell it went, as they are when it leaves the tree. */
  const leftAs = useRef({ answered, filed, onGone });
  useLayoutEffect(() => {
    leftAs.current = { answered, filed, onGone };
  });

  // Taken out of the tree once it has its answer -- a screen opened over the list while it said
  // where the message went back to, that it could not be put back, or that emptying the trash
  // cannot be undone, or while the answer was on its way -- the line is done with, and is
  // forgotten. Held, the screen closed again drew the offer it had answered, and its Undo asked a
  // second time about a message already back. One still only offered comes back with the list,
  // the way it went: it still means what it says. And an answer arriving after it went is about no
  // line on the screen, so it says nothing of where the message went: the list shows it back.
  useEffect(
    () => () => {
      const { answered, filed, onGone } = leftAs.current;
      about.current = null;
      if (
        answered === "asking" ||
        answered === "back" ||
        answered === "tooLate" ||
        offersNothing(filed)
      ) {
        onGone?.();
      }
    },
    [],
  );

  // The clock is the countdown itself rather than a timer beside it. A timer that was restarted
  // whenever somebody stopped hovering gave them five fresh seconds while the circle said one --
  // two clocks disagreeing about the same offer.
  //
  // It stops while somebody is on the notice: reading it, or standing on its button. Five seconds
  // is enough to notice a mistake and not enough to reach the offer by keyboard, since the list is
  // between them and Tab has to cross it -- so without this the offer was taken away from under
  // the very person who had got to it.
  useEffect(() => {
    if (filed === null || held || answering || leaving || left <= 0 || quiet)
      return;

    const tick = window.setTimeout(() => setLeft((was) => was - 1), 1000);
    return () => window.clearTimeout(tick);
  }, [filed, held, answering, leaving, left, quiet]);

  // Out rather than away: taken out of the tree at once it would blink out, and what a person is
  // being told is that something can still be undone.
  useEffect(() => {
    if (filed === null || left > 0) return;

    const gone = window.setTimeout(() => {
      setAnswered("gone");
      onGone?.();
    }, MOVING_MS);
    return () => window.clearTimeout(gone);
  }, [filed, left, onGone]);

  // Before the paint, so a line is never drawn with what the one before it said, and one the key
  // raised is never drawn before its answer.
  useLayoutEffect(() => {
    about.current = filed;
    if (filed === null) return;
    cameWith.current = takeBackAsked;
    setAnswered("offered");
    setLeft(NOTICE_MS / 1000);
    // Only a new line starts over; a press is weighed below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [filed]);

  const takeItBack = useCallback(
    (quietly = false) => {
      if (
        filed === null ||
        filed === "forGood" ||
        isRefused(filed) ||
        asking.current === filed
      )
        return;

      // A message marked read by being opened is put back by marking it unread, which always works.
      // The way back for the others is a queued instruction that may already have gone through, and
      // that is why they can be told it is too late; this one never can.
      if (filed.what === "read") {
        setAnswered("gone");
        onUnreadAgain?.(filed.messageId, filed.folderId);
        return;
      }
      // Nothing brings back what was thrown away for good, and the line the key raised says so.
      if (filed.what === "erased") {
        setAnswered("tooLate");
        return;
      }

      // Taking it back is one action and two things underneath: while the instruction is waiting it
      // is simply removed, and once it has gone through the message is asked for back — a second
      // instruction, which the list shows the same way it showed the first. Either way the message
      // is coming home, and the answer here says only whether anything could be done at all.
      //
      // Asked once, however often it is asked for: a second way back while the first is on its way
      // would be a second instruction about a message the first is already bringing home.
      const asked = filed;
      asking.current = asked;
      setAnswering(true);
      if (quietly) setAnswered("asking");
      // A press of several is taken back as one, and answered with the messages coming back: one
      // of them may have nothing that can be done while the rest come home.
      const together = filedTogether<ChosenDto>(
        { messageId: asked.messageId, folderId: asked.folderId },
        asked.others,
      );
      const several = together.length > 1;
      const takingBack = several
        ? undoActions(together)
        : undoAction(asked.messageId, asked.folderId).then((back) =>
            back ? together : [],
          );
      // Raised by the key, the line is about a message that may be in a folder nobody is looking
      // at, and back there changes nothing on the screen: so it says where it went back to. The
      // folder is named while the core answers. A message whose folder's name cannot be had says
      // nothing at all; a press says how many came back, and where, when that is one folder.
      const named =
        quietly && together.every((one) => one.folderId === asked.folderId)
          ? nameOfFolder(asked.folderId, t)
          : Promise.resolve(null);
      Promise.all([takingBack, named])
        .then(([back, name]) => {
          const here = about.current === asked;
          const takenBack = back.length > 0;
          const missing = together.length - back.length;
          const sayingWhere =
            quietly &&
            here &&
            takenBack &&
            missing === 0 &&
            (several || name !== null);
          // Back, whatever this line says by now: the list shows it again either way. The line
          // stays where it goes on to say where they went, or that some of them could not be put
          // back; taken away then, that would be said to nobody.
          const sayingMore = sayingWhere || (here && missing > 0);
          if (takenBack && several)
            onTakenBack(asked.messageId, sayingMore, back);
          else if (takenBack) onTakenBack(asked.messageId, sayingMore);
          if (!here) return;
          if (sayingWhere) {
            setBackIn(name);
            setBackCount(back.length);
            setAnswered("back");
            return;
          }
          setNotBack(missing);
          setAnswered(missing === 0 ? "gone" : "tooLate");
        })
        .catch(() => {
          // It stays as it was: an offer that failed must not look like one that worked. A line the
          // key raised was not drawn yet, and is drawn now as the offer that still stands.
          if (about.current === asked && quietly) setAnswered("offered");
        })
        .finally(() => {
          if (asking.current === asked) asking.current = null;
          setAnswering(false);
        });
    },
    [filed, onTakenBack, onUnreadAgain, t],
  );

  // A press of the key: raised by it, the line is answered before anything of it is drawn; pressed
  // while the line showed, it is the button.
  useLayoutEffect(() => {
    if (takeBackAsked === askedBefore.current) return;
    askedBefore.current = takeBackAsked;

    const raised = cameWith.current === takeBackAsked;
    if (raised || answered === "offered") takeItBack(raised);
    // Only a press is answered here; the line it is about is read as it stands.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [takeBackAsked]);

  if (filed === null || answered === "gone" || quiet) {
    return null;
  }

  // Nothing brings back what emptying the trash deleted, so that is said at once, and nothing is
  // offered. It names the emptying rather than a message: the key may have been pressed for one
  // moved before, which is still wherever it went.
  const said =
    filed === "forGood"
      ? t("list.emptyingCannotBeUndone")
      : isRefused(filed)
        ? describeError(filed.refused, t)
        : answered === "tooLate"
          ? filed.what === "erased"
            ? t("list.erasingCannotBeUndone")
            : filed.others?.length
              ? t("list.cannotBringBackSeveral", { count: notBack })
              : t("list.cannotBringBack")
          : answered === "back"
            ? !filed.others?.length
              ? t("list.movedBackTo", { folder: backIn ?? "" })
              : backIn === null
                ? t("list.movedBackSeveral", { count: backCount })
                : t("list.movedBackToSeveral", {
                    count: backCount,
                    folder: backIn,
                  })
            : filed.what !== "read" && filed.others?.length
              ? t(SEVERAL[filed.what], { count: filed.others.length + 1 })
              : t(ONE[filed.what]);

  return (
    // Floating over the list rather than sitting under it. Under it, it pushed the rows up by its
    // own height the moment it appeared and let them drop when it went -- a list that jumps every
    // time a message is filed. Over them, nothing moves but the notice.
    <div
      aria-live="polite"
      onMouseEnter={() => setHeld(true)}
      onMouseLeave={() => setHeld(false)}
      onFocusCapture={() => setHeld(true)}
      onBlurCapture={() => setHeld(false)}
      className={`pointer-events-auto absolute inset-x-3 bottom-3 z-10 flex items-center gap-3 rounded-lg border border-border bg-popover/95 px-3 py-2 text-sm text-muted-foreground shadow-lg backdrop-blur duration-200 motion-reduce:animate-none ${
        leaving
          ? "animate-out fade-out slide-out-to-bottom-2"
          : "animate-in fade-in slide-in-from-bottom-2"
      }`}
    >
      <Countdown left={left} of={NOTICE_MS / 1000} />
      {/* Wrapped rather than cut short: the box is sized to the text. A line saying a message could
          not be put back names the product, and in some languages, or in a list made narrow, it
          is longer than the notice is wide. */}
      <span className="min-w-0 flex-1">{said}</span>
      {answered === "offered" && !offersNothing(filed) && (
        <button
          type="button"
          onClick={() => takeItBack()}
          className="shrink-0 rounded-md px-2 py-1 font-medium text-foreground hover:bg-muted"
        >
          {t("list.undo")}
        </button>
      )}
    </div>
  );
}

/**
 * What the folder is called where the person sees it, beside the list: its role's word, or the
 * name it has on the server. Nothing when it cannot be found, or the folders cannot be read.
 */
function nameOfFolder(
  folderId: FolderIdDto,
  t: Translator,
): Promise<string | null> {
  return getMailboxTree()
    .then(({ accounts }) => {
      for (const account of accounts) {
        const folder = account.folders.find((one) => one.folderId === folderId);
        if (folder) return folderName(folder, t);
      }
      return null;
    })
    .catch(() => null);
}
