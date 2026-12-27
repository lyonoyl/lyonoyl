import type { ReactNode } from "react";

import type { LeftAt } from "@/entities/mailbox";
import type { ChosenDto } from "@/shared/ipc/generated/ChosenDto";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import type { DensityDto } from "@/shared/ipc/generated/DensityDto";
import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";
import type { ViewScopeDto } from "@/shared/ipc/generated/ViewScopeDto";
import type { Asked } from "@/shared/ui/keys";

import type { Choice } from "./choosing/chosen";
import type { Filed } from "./filing/filed";
import type { FiledOut } from "./useMessageWindows";

/** A press that flags one message, or takes its flag off. */
export type FlagAsked = ChosenDto & { flagged: boolean };

/** What the message list is given, and what it tells whoever draws around it. */
export interface MessageListProps {
  scope: ViewScopeDto;
  density?: DensityDto;
  unreadOnly?: boolean;
  /** Shown instead of the plain "folder is empty" line when the caller has something better. */
  emptyState?: ReactNode;
  /**
   * Draws nothing at all when there is nothing, rather than saying so.
   *
   * For a caller that shows this list beside something else and says "empty" once for both: two
   * lines saying a folder is empty, or one saying it over drafts that are right there above it,
   * is a folder contradicting itself.
   */
  quietWhenEmpty?: boolean;
  /**
   * Told whether the list has answered yet, with what it holds or with a refusal.
   *
   * `onHolds` is unsaid for both a list still asking and one that was refused. A caller that waits
   * for this before drawing something beside it has to tell the two apart, or a refusal would keep
   * it waiting for ever.
   */
  onAnswered?: (answered: boolean) => void;
  /**
   * The message the person is now reading, and the folder they are reading it in.
   *
   * The folder travels with it because nothing downstream can work it out: a message may sit in an
   * inbox and in a folder somebody made, and the copy that is acted on has to be the one on the
   * screen. Asked of the message itself, the answer was whichever placement the index listed first.
   */
  onOpen?: (
    opened: { messageId: string; folderId: FolderIdDto | null } | null,
  ) => void;
  /**
   * A message filed away or thrown out somewhere else in the window, and what became of it — or,
   * `unread`, one marked read by being opened and put back from the notice under the list.
   *
   * The buttons that do it live on the message being read, and the list is what has to close up
   * afterwards. Told rather than asked: waiting for the server to say so is the wait a person
   * reads as nothing having happened.
   */
  filed?: {
    messageId: string;
    state: "gone" | "back" | "unread";
    folderId?: FolderIdDto;
    /** The others of a press of several, which go, or come back, with it. */
    others?: ChosenDto[];
  } | null;
  /**
   * A press over the message being read that flags it, or takes its flag off: a new one for each
   * press, answered once. The list does it, because a flag is drawn on its rows, and says through
   * `onFlagShown` what became of it.
   */
  flagAsked?: FlagAsked | null;
  /**
   * Told whether the message being read is flagged, as the list shows it: when it is first shown,
   * whenever that changes, and when a press here changes it with no row of it in the list. What
   * the reader was told as it opened the message grows old, and this does not.
   */
  onFlagShown?: (messageIds: readonly string[], flagged: boolean) => void;
  /**
   * How many this list holds, once it knows.
   *
   * Told to whoever draws around it rather than asked for again: the pane beside this one says
   * something different when there is nothing to choose, and the trash offers to empty itself
   * only when it has something in it. Both are the same number this already has.
   */
  onHolds?: (holds: number | null) => void;
  /** Bumped by the caller when the index changed, which is when this reads what it holds again. */
  generation?: number;
  /**
   * What the window filed away, kept above the lists: a list made when a folder is opened again
   * takes out what it reads of it still on its way. Without it, a list keeps its own.
   */
  filedOut?: FiledOut;
  /**
   * Told when a message was thrown away or filed from here, in the same words the reader uses.
   *
   * What comes back through `filed` is what closes the list up over it, so a message thrown away
   * by a key and one thrown away by a button leave in exactly the same way.
   */
  onFiled?: (filed: Filed) => void;
  /**
   * Where the person left this mailbox, read once when the list appears: the message they had open
   * is shown chosen again, and nothing is opened or marked by it; the list is scrolled back.
   */
  returnTo?: LeftAt;
  /** Told where the person is in this mailbox, whenever that changes, so it can be returned to. */
  onPlace?: (left: LeftAt) => void;
  /**
   * Told of a message marked read or unread the moment its dot changes, with the write that says
   * so: the counts around the list move in the same frame, and back if the write fails. A press of
   * several is told once for each folder it marked in, with how many: one change to the counts
   * rather than one for each message.
   */
  onMarking?: (
    folderId: FolderIdDto,
    read: boolean,
    written: Promise<number>,
    count?: number,
  ) => void;
  /**
   * Bumped by the caller when the person chose something this list does not hold, which the
   * reader then shows. The list lets go of its own choice: a row still drawn as chosen says the
   * reader is showing it.
   */
  chosenElsewhere?: number;
  /**
   * Told when several messages are selected together, with what can be done to them, and with
   * nothing once they are not: the reading pane offers to act on them while nothing is being read.
   */
  onChoose?: (choice: Choice | null) => void;
  /**
   * What a key asked, a new one for each press: the list answers the two that go to the next unread
   * message and the previous one, each press once, and leaves the rest to whoever shows the message.
   */
  asked?: Asked | null;
  /** Whether a panel covers the window, under which the menu bar acts on nothing here. */
  covered?: boolean;
  /** Told what the core refused a press on one message with, which the list has nowhere to say. */
  onRefused?: (refused: CommandError) => void;
}
