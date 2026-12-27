import { useEffect, useRef } from "react";

import { folderName } from "@/entities/folder";
import { useI18n } from "@/shared/i18n";
import { onMessageAsked, setMenuMessageOffered } from "@/shared/ipc/client";
import type { ChosenDto } from "@/shared/ipc/generated/ChosenDto";
import type { MailboxTreeDto } from "@/shared/ipc/generated/MailboxTreeDto";
import type { MessageAskedDto } from "@/shared/ipc/generated/MessageAskedDto";
import type { MessageOfferedDto } from "@/shared/ipc/generated/MessageOfferedDto";

import { factsOf, type Choice, type ChosenAction, type One } from "../choosing/chosen";

/** Nothing the Message menu could act on: no list of mail, or the window covered. */
export const NOTHING_OFFERED: MessageOfferedDto = {
  archive: false,
  moveToJunk: false,
  notJunk: false,
  moveToTrash: false,
  deleteForGood: false,
  markRead: false,
  markUnread: false,
  flag: false,
  unflag: false,
  nextUnread: false,
  previousUnread: false,
  places: [],
};

/** The items that go to another message, where the rest act on the one read, or those selected. */
type Going = "nextUnread" | "previousUnread";

/** What an item of the Message menu asks for, in the words the list's own controls use. */
function asking(asked: Exclude<MessageAskedDto, { item: Going }>): ChosenAction {
  switch (asked.item) {
    case "archive":
      return { what: "archive" };
    case "moveTo":
      return { what: "moveTo", folderId: asked.folder };
    case "moveToJunk":
      return { what: "junk", junk: true };
    case "notJunk":
      return { what: "junk", junk: false };
    case "moveToTrash":
      return { what: "delete" };
    case "deleteForGood":
      return { what: "deleteForGood" };
    case "markRead":
      return { what: "markRead", read: true };
    case "markUnread":
      return { what: "markRead", read: false };
    case "flag":
      return { what: "flag", flagged: true };
    case "unflag":
      return { what: "flag", flagged: false };
  }
}

/** Whether the item chosen is one the menu offers now: a folder of Move To among its folders. */
function offeredNow(offered: MessageOfferedDto, asked: MessageAskedDto) {
  return asked.item === "moveTo"
    ? offered.places.some((place) => place.folderId === asked.folder)
    : offered[asked.item];
}

/**
 * The menu bar's Message menu: told what it could do now, and answered when an item is chosen.
 *
 * It acts on what the list's own controls act on — the messages selected together while several
 * are, and the message being read otherwise — and does what they do: the same press as the
 * reading pane's buttons, or what the row's menu and the keys do to one message. Each item is
 * offered only where it would change something, by what the folders say: marking read is greyed
 * over mail already read, flagging over mail already flagged, archiving where the account has
 * nowhere to archive to or every message is there already, moving lists the folders of the one
 * folder they are in, junk is offered outside it and Not Junk in it, where the account keeps any,
 * and in the trash throwing away is for good and asks first. The two that go to the next unread
 * message and the previous one act on the list instead, and are offered while it holds any mail.
 *
 * A hook of the list's because it is the list that knows both, and it goes with the list: while a
 * screen stands over the list there is no list, and the menu is told there is nothing to act on.
 * The menu bar is macOS's alone; elsewhere the window's keys do what its items do.
 */
export function useMessageMenu({
  choice,
  reading,
  onItsRow,
  tree,
  holdsMail,
  covered,
  onReading,
  onUnread,
}: {
  choice: Choice | null;
  /**
   * The message being read, as the list shows it, or nothing while there is none to act on: with
   * its own flag, and not that of another message its row is marked for.
   */
  reading: One | null;
  /**
   * Whether it is read on its row rather than inside an open conversation, where it is marked and
   * never filed: the list plays rows out, and a line under one is not a row. The keys do the same.
   */
  onItsRow: boolean;
  /** The folders, which say what each item would do. */
  tree: MailboxTreeDto | null;
  /** Whether the list has a row to go to. */
  holdsMail: boolean;
  /** Whether a panel covers the window, under which nothing is acted on. */
  covered: boolean;
  /** Does it to the message being read, the way the row's menu and the keys do. */
  onReading: (action: ChosenAction, one: ChosenDto) => void;
  /** Goes to the next unread message, or `up` the list to the previous one. */
  onUnread: (up: boolean) => void;
}) {
  const { t } = useI18n();
  const facts =
    choice ??
    (reading === null || !onItsRow ? null : factsOf(tree, [reading]));
  const offered: MessageOfferedDto = covered
    ? NOTHING_OFFERED
    : {
        archive: facts?.archive ?? false,
        moveToJunk: facts !== null && facts.junk && !facts.inJunk,
        notJunk: facts?.inJunk ?? false,
        moveToTrash: facts !== null && !facts.inTrash,
        deleteForGood: facts?.inTrash ?? false,
        markRead: choice?.unread ?? reading?.unread ?? false,
        markUnread: choice?.read ?? (reading !== null && !reading.unread),
        flag: choice?.unflagged ?? (reading !== null && !reading.flagged),
        unflag: choice?.flagged ?? reading?.flagged ?? false,
        nextUnread: holdsMail,
        previousUnread: holdsMail,
        places: (facts?.places ?? []).map((folder) => ({
          folderId: folder.folderId,
          name: folderName(folder, t),
        })),
      };

  /** What the menu was last told, so it is told only of a change. */
  const told = useRef<string | null>(null);
  const saying = JSON.stringify(offered);
  useEffect(() => {
    if (told.current === saying) return;
    told.current = saying;
    void setMenuMessageOffered(JSON.parse(saying) as MessageOfferedDto).catch(
      () => {
        /* Not told, the items keep what they last showed until the next change. */
      },
    );
  }, [saying]);
  useEffect(
    () => () => {
      void setMenuMessageOffered(NOTHING_OFFERED).catch(() => {});
    },
    [],
  );

  /** What is true when an item is chosen, rather than when the listener was put in place. */
  const latest = { choice, reading, covered, onReading, onUnread, offered };
  const now = useRef(latest);
  now.current = latest;

  useEffect(() => {
    let stopListening: (() => void) | null = null;
    let listening = true;

    void onMessageAsked((asked) => {
      const { choice, reading, covered, onReading, onUnread, offered } =
        now.current;
      // Greyed out now, whatever it was when the menu opened: chosen under a panel, or after the
      // message it was offered for was filed, it acts on nothing.
      if (covered || !offeredNow(offered, asked)) return;
      if (asked.item === "nextUnread" || asked.item === "previousUnread") {
        onUnread(asked.item === "previousUnread");
        return;
      }
      const action = asking(asked);
      if (choice !== null) {
        choice.act(action).catch(() => {
          /* Said in the reading pane, which shows the selection and what the core said. */
        });
      } else if (reading !== null) {
        onReading(action, {
          messageId: reading.messageId,
          folderId: reading.folderId,
        });
      }
    })
      .then((stop) => {
        if (listening) stopListening = stop;
        else stop();
      })
      .catch(() => {
        /* The menu cannot reach this window; the keys and buttons still do what it would. */
      });

    return () => {
      listening = false;
      stopListening?.();
    };
  }, []);
}
