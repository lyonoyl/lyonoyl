import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import {
  namedAndOthers,
  type Filed,
  type Notice,
  type PutAway,
} from "@/features/message-list/filing/filed";
import type { FiledOut } from "@/features/message-list/useMessageWindows";
import { onPutAwayFromANotice } from "@/shared/ipc/client";
import type { ChosenDto } from "@/shared/ipc/generated/ChosenDto";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";

/** What the list is told about a message filed somewhere else in the window, as `filed`. */
type ToldTheList = {
  messageId: string;
  state: "gone" | "back" | "unread";
  folderId?: FolderIdDto;
  /** The others of a press of several, which go with it, or come back with it. */
  others?: ChosenDto[];
} | null;

/**
 * The message just filed away and what became of it, as the list, the reader and the notice under
 * the list hear it, with the way back that the notice's button offers and the key offers too.
 *
 * Two panes, one action: the buttons are on the message being read, the row is in the list, and
 * the line saying what happened belongs under the list rather than on a message nobody is looking
 * at any more. Held in one place because the three must tell one story: a message comes back once,
 * whichever way back asked for it, and the corner under the list is free exactly when the notice
 * has nothing to say there.
 *
 * `setListGeneration` is the list's own, bumped when a message is back so the list reads itself
 * again.
 */
export function useFiling(
  setListGeneration: (bump: (generation: number) => number) => void,
) {
  /** The message that has just been filed away, which the list and the reader are told. */
  const [filed, setFiled] = useState<Filed | null>(null);
  /**
   * What the notice under the list is about: the message just filed, what the key has asked for
   * back since, or a press the core refused.
   *
   * Kept apart from `filed`. The key raising the notice again about a message filed a minute ago
   * must not tell the list to play that row out a second time.
   */
  const [notice, setNotice] = useState<Notice | null>(null);
  /**
   * What the key takes back, for as long as the window is open: the last message somebody filed
   * away or threw out themselves, here or with a notification's button, or the trash emptied after
   * it. Not only while the notice shows, since the core can put a message back long after the
   * notice has gone.
   */
  const putAway = useRef<PutAway | null>(null);
  /** Whether that is a message the key would take back now, which greys the menu's Undo or not. */
  const [canTakeBack, setCanTakeBack] = useState(false);
  /** Bumped when somebody asks for it back by key; the notice is what knows how to answer. */
  const [takeBackAsked, setTakeBackAsked] = useState(0);
  /**
   * What the notice is asking the core to take back, while the answer is on its way. Held here
   * rather than in the notice, which a screen opened in the meantime takes out of the tree: the
   * key pressed again once it has closed would ask a second time, and the late first answer would
   * leave the second line saying the message could not be put back over a list that has it.
   */
  const inFlight = useRef<PutAway | null>(null);
  /**
   * The one just put back, which is a different thing to tell the list than a filing, and the
   * others of its press coming back with it.
   */
  const [back, setBack] = useState<{
    messageId: string;
    others?: ChosenDto[];
  } | null>(null);
  /**
   * Every message filed away here, kept for the window's life: a list made later, for a folder
   * opened again before the server has answered, takes out what it reads still on its way.
   */
  const [filedOut] = useState<FiledOut>(() => new Map());
  /** A message marked read by being opened and put back to unread from the notice. */
  const [unreadAgain, setUnreadAgain] = useState<{
    messageId: string;
    folderId: FolderIdDto;
  } | null>(null);
  // Handed to the list once. The list marks it in the effects of the render that carries it, which
  // run before this one; left standing, a list remounted by a change of mailbox would mark it again.
  useEffect(() => {
    if (unreadAgain !== null) setUnreadAgain(null);
  }, [unreadAgain]);

  const filedAway = useCallback((what: Filed) => {
    setBack(null);
    setFiled(what);
    setNotice(what);
    // Not a message marked read by being opened, which nobody asked for: `PutAway` says why. One
    // thrown away for good is what the key would be asked for, and it says nothing brings it back.
    if (what.what !== "read") {
      putAway.current = what;
      setCanTakeBack(what.what !== "erased");
    }
  }, []);

  /** A press the core refused before writing anything, said where a filing is said. */
  const refused = useCallback((error: CommandError) => {
    setNotice({ refused: error });
  }, []);

  const putBack = useCallback(
    (messageId: string, sayingMore = false, coming?: ChosenDto[]) => {
      // Back, by the notice's button or by the key: nothing is left for the key to take back, and
      // nothing for the notice to say about it -- unless the line goes on to say where the message
      // went back to, or how many of a press could not come, and then goes by itself, as any does.
      const about = (one: Notice | null) =>
        one !== null &&
        one !== "forGood" &&
        !("refused" in one) &&
        one.messageId === messageId;
      if (about(putAway.current)) {
        putAway.current = null;
        setCanTakeBack(false);
      }
      if (!sayingMore) setNotice((was) => (about(was) ? null : was));
      // A press of several comes back as the messages the core is bringing back, which need not be
      // all of them, nor the one the press is named by.
      const apart = coming === undefined ? null : namedAndOthers(coming);
      setBack(
        apart === null
          ? { messageId }
          : { messageId: apart.named.messageId, others: apart.others },
      );
      // Read again as well as shown again: once the server has carried the filing out and a pass
      // has read it back, the list no longer holds the row it would show, and only its own answer
      // -- the way back laid over the index -- brings the message back into it.
      setListGeneration((generation) => generation + 1);
    },
    [setListGeneration],
  );

  // A message put away with a notification's button is one filed here: the row goes, the line under
  // the list says what became of it, and the key takes it back as it takes back the rest. Heard
  // however the window is, since the button is pressed with the window behind everything else.
  useEffect(() => {
    let active = true;
    let stop: (() => void) | null = null;

    onPutAwayFromANotice((put) =>
      filedAway({
        messageId: put.messageId,
        folderId: put.folderId,
        what: put.what,
      }),
    )
      .then((unlisten) => {
        if (active) stop = unlisten;
        else unlisten();
      })
      .catch(() => {
        /* Without the bridge no notification puts anything away, so there is nothing to hear. */
      });

    return () => {
      active = false;
      stop?.();
    };
  }, [filedAway]);

  /**
   * Forgotten once the notice about it has gone from the screen.
   *
   * What this holds is "there is a notice showing". Never cleared, it would stay true for the rest
   * of the session after the first message anybody filed -- and anything else that wants the same
   * corner, like the offer to empty the trash, would never be seen again.
   */
  const forgetWhatWasFiled = useCallback(() => {
    setFiled(null);
    setNotice(null);
  }, []);

  /** Put back to unread from the notice: the list marks it, and the notice is off the screen. */
  const markUnreadAgain = useCallback(
    (messageId: string, folderId: FolderIdDto) => {
      setUnreadAgain({ messageId, folderId });
      setNotice(null);
    },
    [],
  );

  /**
   * The trash emptied: the last thing done to mail now, and the one thing nothing brings back, so
   * the key says so rather than reaching past it for what was put away before.
   *
   * What it threw away leaves the list at once, as a press of several deleted for good does, and
   * the line under the list says how many: to the person they are gone when they answer the
   * question, and the server's part is the queue's.
   */
  const trashEmptied = useCallback(
    (emptied: ChosenDto[]) => {
      const apart = namedAndOthers(emptied);
      if (apart !== null) {
        filedAway({
          messageId: apart.named.messageId,
          folderId: apart.named.folderId,
          what: "erased",
          others: apart.others,
        });
      }
      putAway.current = "forGood";
      setCanTakeBack(false);
    },
    [filedAway],
  );

  /**
   * The key: the notice is raised about what was last put away and asked for it back. Nothing
   * while an answer is on its way, which is what the press would ask for again.
   */
  const takeBackByKey = useCallback(() => {
    const last = putAway.current;
    if (last === null || inFlight.current !== null) return;
    setNotice(last);
    setTakeBackAsked((asked) => asked + 1);
  }, []);

  // Made again only when one of them changes: the list answers what it is told once a new one
  // comes, and one made again at every render of the window would be a new one every time.
  const told = useMemo<ToldTheList>(
    () =>
      unreadAgain !== null
        ? { ...unreadAgain, state: "unread" }
        : back !== null
          ? { messageId: back.messageId, state: "back", others: back.others }
          : // A message marked read has not gone anywhere. Telling the list it had would slide
            // out the row somebody is reading.
            filed === null || filed.what === "read"
            ? null
            : {
                messageId: filed.messageId,
                state: "gone",
                folderId: filed.folderId,
                others: filed.others,
              },
    [unreadAgain, back, filed],
  );

  return {
    filed,
    filedOut,
    notice,
    takeBackAsked,
    inFlight,
    canTakeBack,
    told,
    filedAway,
    refused,
    putBack,
    forgetWhatWasFiled,
    markUnreadAgain,
    trashEmptied,
    takeBackByKey,
  };
}
