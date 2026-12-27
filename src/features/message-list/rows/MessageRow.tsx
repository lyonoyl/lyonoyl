import { memo } from "react";

import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
} from "@/shared/ui/primitives/context-menu";
import type { DensityDto } from "@/shared/ipc/generated/DensityDto";
import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";
import type { ListRowDto } from "@/shared/ipc/generated/ListRowDto";
import type { MailboxTreeDto } from "@/shared/ipc/generated/MailboxTreeDto";
import { CARRYING_MAIL, carryMail, putMailDown } from "@/shared/ui/carriedMail";

import { carriedBy } from "../choosing/carrying";
import { isMarked, type Choice } from "../choosing/chosen";
import { ConversationSize } from "./ConversationSize";
import { FlagMark } from "./FlagMark";
import { RowMenu } from "./RowMenu";
import { ROW_HEIGHT, rowId } from "./rows";
import { MailboxAddress } from "./MailboxAddress";
import type { RowWords } from "./rowWords";
import type { Click } from "../choosing/usePicked";

/** The preview's lines, by how many fit in the row; each class written whole for the sheet. */
const PREVIEW_CLAMP: Record<number, string> = {
  1: "line-clamp-1",
  2: "line-clamp-2",
  3: "line-clamp-3",
};

/**
 * One row of the message list.
 *
 * Drawing only. Everything it needs is passed in already decided — which row is selected, what its
 * strings say in this language, whether it is on its way out, what the folders say its menu can
 * do — so the row stays a thing that draws rather than a thing that decides, and the list beside it
 * stays about behaviour.
 */
export const MessageRow = memo(function MessageRow({
  onUnfold,
  unfolded,
  index,
  of,
  offset,
  row,
  active,
  cursor,
  together,
  tree,
  separated,
  density,
  dates,
  words,
  onTryAgain,
  onSelect,
  onToggleRead,
  onFlag,
  onArchive,
  onJunk,
  onMove,
  onThrowAway,
  going,
  faint,
}: {
  index: number;
  /** How many rows the list holds, so a row can say where it sits among them. */
  of: number;
  offset: number;
  row: ListRowDto | undefined;
  /** Whether it is drawn chosen: the row selected, or one of several selected together. */
  active: boolean;
  /**
   * Whether the list's place is on it, drawn apart from being chosen: while several are selected,
   * or while the place walks away from the message being read, it is where Space acts.
   */
  cursor: boolean;
  /**
   * The messages selected together, when this row is one of them: its menu then does what it
   * offers to every one of them, as the reading pane's buttons do.
   */
  together: Choice | null;
  /** The folders, which say what the row's menu offers. */
  tree: MailboxTreeDto | null;
  /** Whether this row is on its way out of the list right now. */
  going: boolean;
  /** Whether a press on it is being written down. */
  faint: boolean;
  /** Whether a line is drawn under this row. */
  separated: boolean;
  density: DensityDto;
  dates: Intl.DateTimeFormat;
  words: RowWords;
  onTryAgain: (messageId: string, folderId: FolderIdDto) => void;
  /**
   * The row was chosen, with what the click held down. Choosing is what opens a message, and the
   * list does the opening: it is the one way in, so a message opened is a message marked read,
   * however it was chosen. With Cmd, Ctrl or Shift held, the list selects several instead.
   */
  onSelect: (index: number, how?: Click) => void;
  onToggleRead: (
    messageId: string,
    folderId: FolderIdDto,
    read: boolean,
  ) => void;
  /** Flags the message the row shows, or takes the mark off the row. */
  onFlag: (row: ListRowDto, flagged: boolean) => void;
  /** Opens the conversation this row stands for, or closes it. */
  onUnfold: (conversationId: string, messageId: string) => void;
  /** Whether its messages are showing under it. */
  unfolded: boolean;
  onArchive: (messageId: string, folderId: FolderIdDto) => void;
  onJunk: (messageId: string, folderId: FolderIdDto, junk: boolean) => void;
  onMove: (messageId: string, folderId: FolderIdDto, to: FolderIdDto) => void;
  onThrowAway: (messageId: string, folderId: FolderIdDto) => void;
}) {
  const {
    placeholder,
    markRead,
    markUnread,
    flagged,
    tryAgain,
    explanations,
    noSubject,
    unknownSender,
    mailboxLine,
    menu,
  } = words;
  const compact = density === "compact";
  // Held in one place because a folder identifier is what the read toggle and the retry link both
  // act on, and reading it again inside a click handler loses what the branch above it proved.
  const inFolder = row?.folderId ?? null;
  const stoppedBecause =
    row?.stopped == null
      ? null
      : (explanations[row.stopped] ?? explanations.theServerRefused);
  // The preview gives up a line to each line drawn under it, so that nothing under it is cut off:
  // three lines alone, one fewer under an action that stopped, one fewer under the mailbox's name.
  const previewLines =
    3 -
    (row?.stopped != null && inFolder !== null ? 1 : 0) -
    (row?.mailbox !== undefined ? 1 : 0);

  const drawn = (
    <div
      id={rowId(index)}
      role="option"
      // Where this row sits, and how many there are. The list draws thirty rows out of forty
      // thousand, so without these a reader counts the ones in the page and says "3 of 30" about
      // a message three thousand rows down — a number that is wrong and sounds authoritative.
      aria-posinset={index + 1}
      aria-setsize={of}
      aria-selected={active}
      aria-busy={row === undefined}
      onClick={(event) => onSelect(index, event)}
      // Picked up to be dropped on a folder in the sidebar, which files it as Move To does. Marked
      // as something the window drags itself, or the drag is cancelled before it starts.
      draggable={row !== undefined && inFolder !== null}
      data-drags={row !== undefined && inFolder !== null ? "" : undefined}
      onDragStart={(event) => {
        const mail =
          row === undefined || inFolder === null
            ? null
            : carriedBy({
                messageId: row.messageId,
                folderId: inFolder,
                together,
                tree,
                onMove,
              });
        if (row === undefined || mail === null) {
          event.preventDefault();
          return;
        }
        // Something has to be carried or nothing is ever dropped. Under a type only this window
        // knows, so a row dropped on another application hands it nothing it reads.
        event.dataTransfer.effectAllowed = "move";
        event.dataTransfer.setData(CARRYING_MAIL, row.messageId);
        carryMail(mail);
      }}
      onDragEnd={putMailDown}
      style={{
        transform: `translateY(${offset}px)`,
        height: `${ROW_HEIGHT[density]}px`,
      }}
      // The outer box is the virtualizer's: exactly where the row goes and exactly how tall it is.
      // Everything visible lives one level in, so the geometry a hundred thousand rows depend on is
      // never a thing a change of appearance can move.
      //
      // The line between two rows is drawn here, inset to the same width as the highlight and only
      // where one belongs. A pseudo-element rather than an element: this renders per visible row,
      // and a rule is not worth a node.
      data-separated={separated ? "true" : undefined}
      // The place is animated, the drawing is not. Scrolling never changes a row's place — the
      // virtualizer lays every row out against the whole list, and moving the viewport moves no
      // row — so this only ever runs when the list itself gained or lost something above this row.
      className="absolute inset-x-0 top-0 cursor-default px-2 py-px transition-transform duration-200 ease-out motion-reduce:transition-none after:absolute after:inset-x-4 after:bottom-0 after:hidden after:h-px after:bg-border/60 after:content-[''] data-[separated]:after:block"
    >
      <div
        // The highlight: inset from the edges and rounded to the same corner the chosen account in
        // the sidebar has, so "this is the one you are on" looks the same wherever it is said.
        //
        // Two ways of being on the way out. One this window did, which slides off and takes its
        // place with it — the movement is what says "that worked" before any server has answered.
        // One somebody else's window did, or this one before it was last closed: that message is
        // still where it was and cannot be moved out from under the reader, so it only fades.
        className={`flex h-full gap-3 overflow-hidden rounded-md px-2 transition-[opacity,translate] duration-200 ease-out motion-reduce:transition-none ${
          // Compact, the row is measured by what it holds: the mailbox's name stands in it only
          // where the subject keeps room beside it.
          compact
            ? "@container items-center py-2"
            : "items-start pt-3 pb-[0.5625rem]"
        } ${
          // In forced colors a background is the window's own and a ring is not drawn at all, so
          // chosen is an outline in the system's colour for it, and the place a dashed border.
          active
            ? "bg-muted forced-colors:outline-2 forced-colors:-outline-offset-2 forced-colors:outline-[Highlight] forced-colors:outline-solid"
            : ""
        } ${
          cursor
            ? "ring-1 ring-ring ring-inset forced-colors:border forced-colors:border-dashed forced-colors:border-[CanvasText]"
            : ""
        } ${
          going
            ? "translate-x-12 opacity-0 rtl:-translate-x-12"
            : // On its way out, or on its way in and not carried yet, or being written down. Faint
              // each way: the row is true about what was asked for and not yet true about where
              // the message is, and that is one state to a person looking at it.
              row?.leaving || row?.arriving || faint
              ? "opacity-40"
              : ""
        }`}
      >
        {row === undefined ? (
          <span className="self-center text-xs text-muted-foreground">
            {placeholder}
          </span>
        ) : (
          <>
            {/* The dot says whether a message has been read, and is also how that is changed:
                the thing showing the state is the thing that sets it, which is one fewer place to
                look. The click is kept off the row, because opening a message is what marks it
                read by accident. */}
            {inFolder === null ? (
              <span
                aria-hidden="true"
                className={`size-2 shrink-0 rounded-full ${compact ? "" : "mt-1.5"} ${
                  row.unread ? "bg-primary" : "bg-transparent"
                }`}
              />
            ) : (
              <button
                type="button"
                tabIndex={-1}
                aria-label={row.unread ? markRead : markUnread}
                onClick={(event) => {
                  event.stopPropagation();
                  onToggleRead(row.messageId, inFolder, row.unread);
                }}
                className={`size-2 shrink-0 rounded-full transition-colors ${
                  compact ? "" : "mt-1.5"
                } ${
                  row.unread
                    ? "bg-primary hover:bg-primary/70"
                    : "bg-transparent hover:bg-muted-foreground/40"
                }`}
              />
            )}

            {compact ? (
              <>
                <span
                  dir="auto"
                  // A column every row of the list shares, the kept drafts and the mail on its way
                  // above included. Wider, beside a date written longer, as in Portuguese or
                  // Vietnamese, it leaves the subject a few letters of the narrowest list, or none:
                  // so a flag stands at the end of this column, and the subject begins where it did.
                  className={`${isMarked(row) ? "w-34" : "w-40"} shrink-0 truncate text-xs text-muted-foreground`}
                >
                  {row.sender ?? unknownSender}
                </span>
                {isMarked(row) && <FlagMark said={flagged} />}
                <span
                  dir="auto"
                  className={`flex-1 truncate text-xs ${row.unread ? "font-semibold" : ""}`}
                >
                  {row.subject ?? noSubject}
                </span>
                <ConversationSize
                  of={row.inConversation}
                  open={unfolded}
                  onToggle={() => {
                    if (row.conversationId !== null) {
                      onUnfold(row.conversationId, row.messageId);
                    }
                  }}
                />
                {/* Something a person asked for could not be carried out. Drawn here as well
                    as in the roomy row, because a row that is 40 pixels tall is still a row
                    somebody pressed a key on — and left out, a failed action was invisible in
                    this density with no way at all to ask again. One line, so it fits: what
                    stopped it, truncated, and the button beside it. */}
                {row.stopped !== null && inFolder !== null && (
                  <span className="flex min-w-0 shrink items-center gap-1.5 text-[0.6875rem] text-destructive">
                    <span className="truncate">{stoppedBecause}</span>
                    <button
                      type="button"
                      tabIndex={-1}
                      onClick={(event) => {
                        event.stopPropagation();
                        onTryAgain(row.messageId, inFolder);
                      }}
                      className="shrink-0 underline underline-offset-2 hover:no-underline"
                    >
                      {tryAgain}
                    </button>
                  </span>
                )}
                {/* The address of the mailbox the message is in, where the list holds more than
                    one: beside the date, the one other thing a row says about where and when it
                    arrived, and brighter than it, as the roomy row draws it. Only in a row wide
                    enough for it: at the narrowest a compact row has room for the sender, the
                    subject and the date alone, and the reading pane names the mailbox. */}
                {row.mailbox !== undefined && (
                  <MailboxAddress
                    address={row.mailbox}
                    said={mailboxLine(row.mailbox)}
                    className="hidden max-w-32 text-[0.6875rem] font-medium text-foreground/70 @xl:flex"
                  />
                )}
                <time
                  dateTime={new Date(row.receivedAt * 1000).toISOString()}
                  className="shrink-0 text-[0.6875rem] text-muted-foreground"
                >
                  {dates.format(new Date(row.receivedAt * 1000))}
                </time>
              </>
            ) : (
              // Three sizes, largest first: who wrote, what about, and what it says. The eye should
              // be able to skip the list on senders alone and stop only where it means to.
              //
              // The date sits above the text rather than beside it. A column of its own would take
              // its width from every line of every message, for the sake of eight characters on the
              // first one.
              <div className="flex min-w-0 flex-1 flex-col gap-0.5 self-stretch">
                <div className="flex min-w-0 items-baseline gap-2">
                  <span
                    dir="auto"
                    // Read and unread differ by weight and by how bright they are. Weight alone is a
                    // difference a person has to look for; the pair is one they see.
                    className={`min-w-0 flex-1 truncate text-[0.8125rem] leading-tight ${
                      row.unread
                        ? "font-semibold text-foreground"
                        : "font-medium text-foreground/70"
                    }`}
                  >
                    {row.sender ?? unknownSender}
                  </span>
                  {isMarked(row) && <FlagMark said={flagged} />}
                  <time
                    dateTime={new Date(row.receivedAt * 1000).toISOString()}
                    className="shrink-0 text-[0.6875rem] text-muted-foreground"
                  >
                    {dates.format(new Date(row.receivedAt * 1000))}
                  </time>
                </div>
                <span className="flex items-center gap-1.5">
                  <span
                    dir="auto"
                    className={`truncate text-xs leading-tight ${
                      row.unread ? "text-foreground" : "text-muted-foreground"
                    }`}
                  >
                    {row.subject ?? noSubject}
                  </span>
                  <ConversationSize
                    of={row.inConversation}
                    open={unfolded}
                    onToggle={() => {
                      if (row.conversationId !== null) {
                        onUnfold(row.conversationId, row.messageId);
                      }
                    }}
                  />
                </span>
                {row.preview && (
                  <span
                    dir="auto"
                    className={`${PREVIEW_CLAMP[previewLines]} text-[0.625rem] leading-snug text-muted-foreground`}
                  >
                    {row.preview}
                  </span>
                )}

                {/* Something a person asked for could not be carried out. Shown on the row it was
                    about, with what stopped it and a way to ask again — an explanation with no way
                    out is a dead end rather than a message. */}
                {row.stopped !== null && inFolder !== null && (
                  <span className="mt-0.5 flex items-center gap-2 text-[0.625rem] leading-snug text-destructive">
                    <span className="truncate">{stoppedBecause}</span>
                    <button
                      type="button"
                      tabIndex={-1}
                      onClick={(event) => {
                        event.stopPropagation();
                        onTryAgain(row.messageId, inFolder);
                      }}
                      className="shrink-0 underline underline-offset-2 hover:no-underline"
                    >
                      {tryAgain}
                    </button>
                  </span>
                )}

                {/* The address of the mailbox the message is in, where the list holds more than
                    one: the To line is whatever the sender wrote, and says nothing of whose mailbox
                    it reached. At the foot of the row, where it stands on every row whatever is
                    above it, and at its end, under the date, brighter than the preview: where the
                    preview starts its lines and in its colour, it reads as one more line of it. */}
                {row.mailbox !== undefined && (
                  <MailboxAddress
                    address={row.mailbox}
                    said={mailboxLine(row.mailbox)}
                    className="mt-auto flex max-w-full self-end text-[0.625rem] leading-tight font-medium text-foreground/70"
                  />
                )}
              </div>
            )}
          </>
        )}
      </div>
    </div>
  );

  // A row still being fetched has nothing to act on, so it is drawn without a menu rather than
  // with one whose every entry is unavailable.
  if (row === undefined || inFolder === null) return drawn;

  return (
    <ContextMenu>
      {/* On the box the virtualizer places, and merged into it rather than wrapped around it: a
          box of its own here would be a second thing at the same coordinates, and the geometry a
          hundred thousand rows depend on is not a place to add one. */}
      <ContextMenuTrigger asChild>{drawn}</ContextMenuTrigger>
      <ContextMenuContent
        aria-label={together === null ? menu.forMessage : menu.forChosen}
      >
        <RowMenu
          messageId={row.messageId}
          folderId={inFolder}
          unread={row.unread}
          flagged={isMarked(row)}
          onToggleRead={onToggleRead}
          onFlag={(flagging) => onFlag(row, flagging)}
          onArchive={onArchive}
          onJunk={onJunk}
          onMove={onMove}
          onThrowAway={onThrowAway}
          together={together}
          tree={tree}
          words={menu}
        />
      </ContextMenuContent>
    </ContextMenu>
  );
});
