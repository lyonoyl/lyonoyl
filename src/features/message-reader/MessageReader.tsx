import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";
import type { ShowPicturesDto } from "@/shared/ipc/generated/ShowPicturesDto";
import {
  Archive,
  ChevronDown,
  Download,
  Flag,
  FolderInput,
  Forward,
  Inbox,
  OctagonAlert,
  Printer,
  Reply,
  ReplyAll,
  Trash2,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";

import { folderName, whereItCanGo } from "@/entities/folder";
import {
  answerFromLink,
  answerTo,
  forwardOf,
  forwardWholeOf,
  writingTo,
  type Answer,
} from "@/entities/message";
import { describeError, listOf, useI18n } from "@/shared/i18n";
import {
  answerAudience,
  archiveMessage,
  deleteMessage,
  forgetAttachment,
  forwardMessage,
  getMailboxTree,
  moveMessage,
  getMessage,
  isCommandError,
  junkMessages,
  printMessage,
  saveMessage,
  writeFromLink,
} from "@/shared/ipc/client";
import { ForGood } from "@/shared/ui/ForGood";
import type { Asked } from "@/shared/ui/keys";
import { Button } from "@/shared/ui/primitives/button";
import { useForGood } from "@/shared/ui/useForGood";
import { useMenuByKey } from "@/shared/ui/useMenuByKey";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/shared/ui/primitives/dropdown-menu";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/shared/ui/primitives/tooltip";
import { MessageBody } from "./MessageBody";
import { printedHeading } from "./printed";
import { Recipients } from "./Recipients";
import { Sender } from "./Sender";
import type { ChosenDto } from "@/shared/ipc/generated/ChosenDto";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import type { FolderDto } from "@/shared/ipc/generated/FolderDto";
import type { MessageDetailsDto } from "@/shared/ipc/generated/MessageDetailsDto";

/**
 * The reading pane.
 *
 * Shows what the index holds, and below it the body — which is read from the server when the
 * message is opened, sanitized in Rust, and shown in a frame of its own rather than here.
 */

/**
 * What the save button is doing.
 *
 * There is no "cancelled": closing the panel puts this back to idle and says nothing. A person who
 * decided not to save does not need to be told what they just decided.
 */
type Saving =
  | { status: "idle" }
  | { status: "asking" }
  | { status: "saved"; name: string }
  | { status: "failed"; error: CommandError };

/**
 * A filing that could not be done, which is the only thing about it this pane still says.
 *
 * What went through is said by the list: the row slides out of it and a line underneath offers the
 * way back. Saying it here as well would put the news on a message that is no longer open.
 */
type JustDone =
  { status: "nothing" } | { status: "failed"; error: CommandError };

/**
 * What the print button is doing: nothing, waiting for the system's dialog to be on its way, or
 * having failed to bring it. What happens in the dialog is the system's, and nothing here says it.
 */
type Printing = "idle" | "asking" | "failed";

type State =
  | { status: "empty" }
  | { status: "loading" }
  | { status: "ready"; message: MessageDetailsDto }
  | { status: "missing" }
  | { status: "failed"; error: CommandError };

export function MessageReader({
  messageId,
  folderId,
  flagged,
  asked = null,
  onReply,
  onForward,
  onWrite,
  onFlag,
  askedToPrint = 0,
  onPrintable,
  onFiled,
  nothingToChoose = false,
  showPictures = "whenAsked",
  askBeforeLinks,
}: {
  messageId: string | null;
  /**
   * The folder the message is being read in, which is what anything done to it is done in.
   *
   * Given by the list rather than read off the message: a message may sit in an inbox and in a
   * folder somebody made, and taking the first placement the index lists acted on whichever of
   * them the server happened to name first.
   */
  folderId: FolderIdDto | null;
  /**
   * Whether it is flagged, as the list says now, or nothing until the list has said: what the
   * message says of itself was true when it was opened, and the list hears of every change since.
   */
  flagged?: boolean;
  /**
   * What the shell heard a key ask of this message: a new one for each press, answered once.
   *
   * Handed down rather than called in here, because what it asks for can fail — who an answer goes
   * to is asked of the core — and the shell has no way to say why nothing opened, where this
   * reader has.
   */
  asked?: Asked | null;
  /**
   * Whether the list beside this holds nothing, and what of: nothing at all, or nothing unread
   * while it shows unread mail alone, when the folder or the search may hold read mail all the
   * same.
   *
   * Then "select a message" is asking somebody to do something they cannot. Beside nothing at all,
   * what is true is that there is nothing here; beside nothing unread, the list says so once, and
   * the pane says nothing, having no line of its own that is true there.
   */
  nothingToChoose?: false | "nothing" | "nothingUnread";
  /**
   * Whether a message fetches what it points at elsewhere without being asked.
   *
   * Handed down rather than read here: the settings screen writes it, the window holds it, and a
   * second reader of the same setting is a second answer to the same question.
   */
  showPictures?: ShowPicturesDto;
  /** Whether every link in the message is asked about before it opens, or only one that pretends. */
  askBeforeLinks?: boolean;
  /**
   * Told when somebody wants to answer this message, with everything an answer needs.
   *
   * Built here because this is where the message is: who wrote it, what it is called, and the
   * conversation it said it belongs to. The window opens the composer with it.
   */
  onReply?: (to: Answer) => void;
  /**
   * Told when somebody wants to pass this message on, with everything the composer opens with:
   * the message and the files it carries, which the core already holds for it.
   */
  onForward?: (forward: Answer) => void;
  /**
   * Told when somebody followed a mail link in this message, with the new message it asks for,
   * written from the account this one came to.
   */
  onWrite?: (answer: Answer) => void;
  /**
   * Told when somebody flags this message, or takes its flag off. The list does it, because a flag
   * is drawn on its rows, and says back through `flagged` what became of it.
   */
  onFlag?: (one: ChosenDto & { flagged: boolean }) => void;
  /** Bumped by the shell when somebody pressed the key for printing, or chose Print in the menu. */
  askedToPrint?: number;
  /**
   * Told whether the message on screen can be printed now, which is while its body is drawn, so
   * that the key and the menu bar's Print are offered while it can.
   */
  onPrintable?: (printable: boolean) => void;
  /**
   * Told when this message has been filed away or thrown out.
   *
   * The list is what closes up over it, and it cannot know: what happens here is written down in
   * the queue and only shows up in a list window once a server has answered.
   */
  onFiled?: (filed: {
    messageId: string;
    folderId: FolderIdDto;
    /**
     * `erased` is thrown away for good, from the trash, which nothing brings back, and `unjunked`
     * is out of junk and into the inbox.
     */
    what: "archived" | "deleted" | "erased" | "junked" | "moved" | "unjunked";
  }) => void;
}) {
  const { t, language, dir } = useI18n();
  const forGood = useForGood();
  const [state, setState] = useState<State>({ status: "empty" });
  const [saving, setSaving] = useState<Saving>({ status: "idle" });
  const [justDone, setJustDone] = useState<JustDone>({ status: "nothing" });
  /** Whether a filing started here is still outstanding, which is what shuts the buttons. */
  const [filing, setFiling] = useState(false);
  /** Whether the core is still being asked who an answer goes to. */
  const [answering, setAnswering] = useState(false);
  /** Whether the core is still reading the message to pass it on. */
  const [forwarding, setForwarding] = useState(false);
  /** The name the body on screen is held under while a page can be printed from it. */
  const [printable, setPrintable] = useState<string | null>(null);
  const [printing, setPrinting] = useState<Printing>("idle");
  /**
   * Whether this reader is still on the screen, for a message passed on to find somebody to give
   * its files to. Gone, it lets go of them: the core holds them for a composer that will never
   * open.
   */
  const here = useRef(true);
  useEffect(() => {
    here.current = true;
    return () => {
      here.current = false;
    };
  }, []);
  /**
   * Where this message could be filed, once somebody has asked, or why the folders could not be
   * read. Null until then.
   */
  const [elsewhere, setElsewhere] = useState<FolderDto[] | CommandError | null>(
    null,
  );
  /** The menu of those folders, which its button opens and a key. */
  const places = useMenuByKey();

  useEffect(() => {
    if (messageId === null) {
      setState({ status: "empty" });
      return;
    }

    let active = true;
    setState({ status: "loading" });
    // Forgotten with the message it belonged to: the next one may be in another account, and a
    // menu offering that account's folders would offer somewhere this message cannot go.
    setElsewhere(null);
    // The menu goes with the message, and the next one's is not open.
    places.onOpenChange(false);
    // What was saved was saved about the message that was open, and this is a different one.
    setSaving({ status: "idle" });
    setJustDone({ status: "nothing" });
    setFiling(false);
    setAnswering(false);
    setForwarding(false);
    setPrinting("idle");

    getMessage(messageId)
      .then((message) => {
        if (!active) return;
        setState(
          message ? { status: "ready", message } : { status: "missing" },
        );
      })
      .catch((reason: unknown) => {
        if (!active) return;
        setState({
          status: "failed",
          error: isCommandError(reason)
            ? reason
            : { code: "internal", message: "", path: null },
        });
      });

    return () => {
      active = false;
    };
  }, [messageId]);

  // What a key asked, arriving from the shell. What does it is held in a ref and read by an
  // effect, because each is declared past the early returns below, and a hook cannot be: every
  // hook this component has must run on every render, including the ones that show nothing yet.
  const doNow = useRef<Partial<Record<Asked["what"], () => void>>>({});
  const answered = useRef(asked);
  useEffect(() => {
    if (asked === answered.current) return;
    answered.current = asked;
    if (asked !== null) doNow.current[asked.what]?.();
  }, [asked]);

  // The key for printing, and Print in the menu bar, arriving the same way and for the same reason.
  const printNow = useRef<() => void>(() => {});
  const askedPrint = useRef(askedToPrint);
  useEffect(() => {
    if (askedToPrint === askedPrint.current) return;
    askedPrint.current = askedToPrint;
    printNow.current();
  }, [askedToPrint]);

  // Whether the key and the menu offer printing: while a body is drawn here, and not once this has
  // gone.
  const tellPrintable = useRef(onPrintable);
  useEffect(() => {
    tellPrintable.current = onPrintable;
  });
  useEffect(() => {
    tellPrintable.current?.(printable !== null);
  }, [printable]);
  useEffect(() => () => tellPrintable.current?.(false), []);

  const dates = useMemo(
    () =>
      new Intl.DateTimeFormat(language, {
        dateStyle: "full",
        timeStyle: "short",
      }),
    [language],
  );

  // Nothing to do to a message until it is on screen, and then it is that message. A key pressed
  // while the next one is still on its way is not about the one before it, which the refs would
  // otherwise still be holding.
  doNow.current = {};
  printNow.current = () => {};

  // Told apart, because they mean the opposite. "Nothing selected" in front of somebody who has
  // just opened a message is the pane saying they did not do the thing they did — and it is the
  // state a slow server leaves them in for the whole of a fetch.
  if (state.status === "loading") {
    return (
      <p
        aria-busy="true"
        className="m-auto max-w-sm p-8 text-center text-sm text-muted-foreground"
      >
        {t("reading.bodyLoading")}
      </p>
    );
  }

  if (state.status === "empty") {
    if (nothingToChoose === "nothingUnread") return null;

    return (
      <p className="m-auto max-w-sm p-8 text-center text-sm text-muted-foreground">
        {/* Asking somebody to choose from an empty list is asking them to do something they
            cannot. What is true then is that there is nothing here, which is what the list beside
            this says too -- and the two lines sit on the same height for that reason. */}
        {nothingToChoose === "nothing"
          ? t("reading.nothingToRead")
          : t("reading.nothingSelected")}
      </p>
    );
  }

  if (state.status === "missing") {
    return (
      <p className="m-auto max-w-sm p-8 text-center text-sm text-muted-foreground">
        {t("reading.missing")}
      </p>
    );
  }

  if (state.status === "failed") {
    return (
      <p
        role="alert"
        className="m-auto max-w-sm p-8 text-center text-sm text-muted-foreground"
      >
        {describeError(state.error, t)}
      </p>
    );
  }

  const message = state.message;

  /**
   * Asks where this message could go, when somebody opens the menu and not before.
   *
   * The folders belong to the account the message is already in, take messages at all, and are not
   * the one it is in now. The account is found by the folder because the folder is what the reader
   * knows about the message; filing across accounts is not offered, because it would be a copy and
   * a delete rather than a move and this build does neither.
   *
   * Which folders take messages is decided in Rust and arrives as a flag. An interface that read
   * it off the role would carry a second copy of a rule, and the two would part company the day a
   * role is added.
   */
  function findSomewhereToPutIt() {
    if (folderId === null || Array.isArray(elsewhere)) return;

    getMailboxTree()
      .then((tree) => setElsewhere(whereItCanGo(tree, folderId)))
      // Said as what it is, and asked again at the next opening: "no other folder" would be a
      // claim about the account that nobody checked.
      .catch((reason: unknown) =>
        setElsewhere(
          isCommandError(reason)
            ? reason
            : { code: "internal", message: "", path: null },
        ),
      );
  }

  /** What the folder the copy being read is in is for, as the message's placements say. */
  const roleHere = message.placements.find(
    (placement) => placement.folderId === folderId,
  )?.folderRole;
  /** In its account's trash, where throwing away is for good. */
  const inTrash = roleHere === "trash";
  /** In its account's junk, which is where it comes out of it, and whether the account keeps any. */
  const inJunk = folderId !== null && message.junk.includes(folderId);
  const keepsJunk = message.junk.length > 0;
  /**
   * Whether archiving would file anything: not on an account with nowhere to archive to, nor in the
   * folder it files into, which on Gmail is All Mail.
   */
  const archivable = message.archive !== null && message.archive !== folderId;
  /** Flagged in the folder it is read in, which is where a flag is put on it or taken off. */
  const isFlagged =
    flagged ?? (folderId !== null && message.flaggedIn.includes(folderId));

  function toggleFlag() {
    if (folderId === null || filing) return;
    const { messageId } = message;
    onFlag?.({ messageId, folderId, flagged: !isFlagged });
  }

  function file(destination: FolderIdDto) {
    if (folderId === null || filing) return;
    setFiling(true);

    moveMessage(message.messageId, folderId, destination)
      .then((filed) => {
        // Nothing to play out where the message was there already.
        if (filed)
          onFiled?.({ messageId: message.messageId, folderId, what: "moved" });
        else setFiling(false);
      })
      .catch((reason: unknown) => {
        setFiling(false);
        setJustDone({
          status: "failed",
          error: isCommandError(reason)
            ? reason
            : { code: "internal", message: "", path: null },
        });
      });
  }

  function act(what: "archived" | "deleted" | "junked" | "unjunked") {
    // The buttons keep their place while the message under them changes, and it changes within a
    // frame or two of the first click. Without this the second click of an ordinary double-click
    // files a message nobody has seen.
    if (folderId === null || filing) return;
    const placed = folderId;
    // In the trash there is nowhere left to throw it but away for good, which is asked first.
    const erasing = what === "deleted" && inTrash;
    setFiling(true);

    (erasing ? forGood.ask(1) : Promise.resolve(true))
      .then((yes) => {
        if (!yes) {
          setFiling(false);
          return;
        }
        const { messageId } = message;
        return (
          what === "archived"
            ? archiveMessage(messageId, placed)
            : what === "deleted"
              ? deleteMessage(messageId, placed, erasing)
              : junkMessages(
                  [{ messageId, folderId: placed }],
                  what === "junked",
                ).then((moved) => moved.length > 0)
        ).then((filed) => {
          // Nothing to play out where it was where the press would put it already.
          if (!filed) {
            setFiling(false);
            return;
          }
          onFiled?.({
            messageId,
            folderId: placed,
            what: erasing ? "erased" : what,
          });
        });
      })
      .catch((reason: unknown) => {
        setFiling(false);
        setJustDone({
          status: "failed",
          error: isCommandError(reason)
            ? reason
            : { code: "internal", message: "", path: null },
        });
      });
  }

  /** To junk, or out of it: what the button says and the key asks, where the account keeps any. */
  function moveJunk() {
    if (keepsJunk) act(inJunk ? "unjunked" : "junked");
  }

  /** Opens the new message a mail link followed in this one asks for. */
  function writeFrom(name: string) {
    writeFromLink(name)
      .then((link) => onWrite?.(answerFromLink(link, message.accountId)))
      .catch(() => {
        /* A link the core no longer holds for the message being read writes nothing. */
      });
  }

  /** Opens a new message to an address pressed in this one's header. */
  const writeTo =
    onWrite &&
    ((address: string) => onWrite(writingTo(address, message.accountId)));

  /**
   * Opens an answer to this message.
   *
   * Who it goes to is asked for rather than worked out here, so the failure has somewhere to go: a
   * person who pressed the button and got nothing would have no idea why. Nothing opens until the
   * answer is known — a composer that filled its own fields in a moment later is one somebody has
   * already started typing into.
   */
  function answer(everybody: boolean) {
    if (answering) return;
    setAnswering(true);

    answerAudience(message.messageId, everybody)
      .then((answer) => onReply?.(answerTo(message, answer, t, dates)))
      .catch((reason: unknown) => {
        setJustDone({
          status: "failed",
          error: isCommandError(reason)
            ? reason
            : { code: "internal", message: "", path: null },
        });
      })
      .finally(() => setAnswering(false));
  }

  /**
   * Opens this message to be passed on: as its text with the files it carries, or `whole`, as one
   * file that is an exact copy of it, with everything it carries and every bit of how it looks.
   *
   * Read from the message itself in the core, which holds its files before saying which they are;
   * nothing opens until it has answered, for the reason an answer waits. Answered after this
   * reader has gone, the files go with it: nothing will show them, and the core lets them go.
   */
  function forward(whole: boolean) {
    if (forwarding) return;
    setForwarding(true);

    forwardMessage(message.messageId, whole)
      .then((forward) => {
        if (!here.current || onForward === undefined) {
          for (const token of [
            ...forward.files.map((file) => file.token),
            forward.original,
          ])
            if (token !== null) void forgetAttachment(token).catch(() => {});
          return;
        }
        onForward(
          whole
            ? forwardWholeOf(message, forward)
            : forwardOf(message, forward, t, dates),
        );
      })
      .catch((reason: unknown) => {
        if (!here.current) return;
        setJustDone({
          status: "failed",
          error: isCommandError(reason)
            ? reason
            : { code: "internal", message: "", path: null },
        });
      })
      .finally(() => {
        if (here.current) setForwarding(false);
      });
  }

  doNow.current = {
    answer: () => answer(false),
    answerAll: () => answer(true),
    forward: () => forward(false),
    throwAway: () => act("deleted"),
    archive: () => archivable && act("archived"),
    moveTo: () => {
      if (folderId === null || filing) return;
      findSomewhereToPutIt();
      places.openByKey();
    },
    flag: toggleFlag,
    junk: moveJunk,
  };

  /**
   * Opens the system's dialog for printing this message: the body the frame draws, under the lines
   * this pane shows above it. The page is made from the body the core holds for the frame, and
   * nothing of the body passes through here.
   */
  function print() {
    if (printable === null || printing === "asking") return;
    setPrinting("asking");

    printMessage(printable, printedHeading(message, { t, language, dir, dates }))
      .then(() => setPrinting("idle"))
      .catch(() => {
        if (here.current) setPrinting("failed");
      });
  }

  printNow.current = print;

  function save() {
    setSaving({ status: "asking" });

    saveMessage(message.messageId)
      .then((outcome) => {
        setSaving(
          outcome.name === null
            ? { status: "idle" }
            : { status: "saved", name: outcome.name },
        );
      })
      .catch((reason: unknown) => {
        setSaving({
          status: "failed",
          error: isCommandError(reason)
            ? reason
            : { code: "internal", message: "", path: null },
        });
      });
  }

  return (
    // The one place a person may want to take the text with them: the message they are reading.
    <article
      data-selectable
      className="flex min-h-0 flex-1 flex-col overflow-auto"
    >
      <header className="border-b border-border p-6">
        {/* The subject and the buttons share a line while the pane leaves the subject room beside
            them, and the buttons take a line of their own under it when it does not: kept beside
            a subject that wraps, they ran past a window at its smallest, out of reach. A pane
            narrower than the buttons themselves wraps them onto another line, for the same reason. */}
        <div className="flex flex-wrap items-start justify-between gap-x-4 gap-y-2">
          <h1
            dir="auto"
            className="min-w-0 flex-[1_1_12rem] text-lg font-semibold tracking-tight [overflow-wrap:anywhere]"
          >
            {message.subject ?? t("list.noSubject")}
          </h1>

          {/* The message as it arrived, in a file. No path is sent from here: the panel that asks
              where it goes is raised in Rust, and what comes back is a name to show.

              An icon and a hint rather than a word: the arrow into a tray is what people already
              read as "put this on my computer", and the name is still there for anyone who needs
              it — as the hint, and as the button's own name for a screen reader. */}
          <div className="ms-auto flex max-w-full flex-wrap items-center justify-end gap-0.5">
            <Tooltip>
              <TooltipTrigger asChild>
                <Button
                  variant="ghost"
                  size="icon-sm"
                  aria-label={t("reading.reply")}
                  disabled={answering}
                  onClick={() => answer(false)}
                >
                  <Reply className="rtl:-scale-x-100" />
                </Button>
              </TooltipTrigger>
              <TooltipContent>{t("reading.reply")}</TooltipContent>
            </Tooltip>

            {/* Only where there is a room to answer. A message addressed to one person has the
                same two answers, and offering both invites the one that says nothing extra. */}
            {message.addressedToMore && (
              <Tooltip>
                <TooltipTrigger asChild>
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    aria-label={t("reading.replyAll")}
                    disabled={answering}
                    onClick={() => answer(true)}
                  >
                    <ReplyAll className="rtl:-scale-x-100" />
                  </Button>
                </TooltipTrigger>
                <TooltipContent>{t("reading.replyAll")}</TooltipContent>
              </Tooltip>
            )}

            {/* Passing it on as text is one press; the arrow beside it says there is another
                way, and its menu holds both, so what it lists is every way there is. */}
            <div className="flex items-center">
              <Tooltip>
                <TooltipTrigger asChild>
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    aria-label={t("reading.forward")}
                    disabled={forwarding}
                    onClick={() => forward(false)}
                  >
                    <Forward className="rtl:-scale-x-100" />
                  </Button>
                </TooltipTrigger>
                <TooltipContent>{t("reading.forward")}</TooltipContent>
              </Tooltip>

              <DropdownMenu>
                <Tooltip>
                  <TooltipTrigger asChild>
                    <DropdownMenuTrigger asChild>
                      <Button
                        variant="ghost"
                        size="icon-sm"
                        className="w-4"
                        aria-label={t("reading.forwardWays")}
                        disabled={forwarding}
                      >
                        <ChevronDown className="size-3" />
                      </Button>
                    </DropdownMenuTrigger>
                  </TooltipTrigger>
                  <TooltipContent>{t("reading.forwardWays")}</TooltipContent>
                </Tooltip>

                <DropdownMenuContent
                  align="end"
                  // As wide as its longest line rather than as the chevron, at whose width a line
                  // of it has no room.
                  className="w-auto max-w-(--radix-dropdown-menu-content-available-width)"
                >
                  <DropdownMenuItem onSelect={() => forward(false)}>
                    {t("reading.forward")}
                  </DropdownMenuItem>
                  <DropdownMenuItem onSelect={() => forward(true)}>
                    {t("reading.forwardWhole")}
                  </DropdownMenuItem>
                </DropdownMenuContent>
              </DropdownMenu>
            </div>

            {folderId !== null && (
              <>
                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label={t("reading.archive")}
                      disabled={filing || !archivable}
                      onClick={() => act("archived")}
                    >
                      <Archive />
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>{t("reading.archive")}</TooltipContent>
                </Tooltip>

                {/* Only where there is somewhere to put it. A menu whose every entry is refused
                    is a promise the interface cannot keep. */}
                <DropdownMenu
                  open={places.open}
                  onOpenChange={(open) => {
                    places.onOpenChange(open);
                    if (open) findSomewhereToPutIt();
                  }}
                >
                  <Tooltip>
                    <TooltipTrigger asChild>
                      <DropdownMenuTrigger asChild>
                        <Button
                          variant="ghost"
                          size="icon-sm"
                          aria-label={t("reading.moveTo")}
                          disabled={filing}
                        >
                          <FolderInput />
                        </Button>
                      </DropdownMenuTrigger>
                    </TooltipTrigger>
                    <TooltipContent>{t("reading.moveTo")}</TooltipContent>
                  </Tooltip>

                  <DropdownMenuContent
                    align="end"
                    onCloseAutoFocus={places.onCloseAutoFocus}
                    // As wide as its longest line rather than as the button, at whose width a
                    // folder's name has no room.
                    className="w-auto max-w-(--radix-dropdown-menu-content-available-width)"
                  >
                    {elsewhere !== null && !Array.isArray(elsewhere) ? (
                      <DropdownMenuItem disabled>
                        {describeError(elsewhere, t)}
                      </DropdownMenuItem>
                    ) : elsewhere !== null && elsewhere.length === 0 ? (
                      <DropdownMenuItem disabled>
                        {t("reading.moveNowhere")}
                      </DropdownMenuItem>
                    ) : (
                      (elsewhere ?? []).map((folder) => (
                        <DropdownMenuItem
                          key={folder.folderId}
                          onSelect={() => file(folder.folderId)}
                        >
                          <span dir="auto">{folderName(folder, t)}</span>
                        </DropdownMenuItem>
                      ))
                    )}
                  </DropdownMenuContent>
                </DropdownMenu>

                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label={
                        inJunk ? t("reading.notJunk") : t("reading.junk")
                      }
                      disabled={filing || !keepsJunk}
                      onClick={moveJunk}
                    >
                      {inJunk ? <Inbox /> : <OctagonAlert />}
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>
                    {inJunk ? t("reading.notJunk") : t("reading.junk")}
                  </TooltipContent>
                </Tooltip>

                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label={
                        inTrash
                          ? t("reading.deleteForGood")
                          : t("reading.delete")
                      }
                      disabled={filing}
                      onClick={() => act("deleted")}
                    >
                      <Trash2 />
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>
                    {inTrash ? t("reading.deleteForGood") : t("reading.delete")}
                  </TooltipContent>
                </Tooltip>

                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label={
                        isFlagged ? t("reading.unflag") : t("reading.flag")
                      }
                      disabled={filing}
                      onClick={toggleFlag}
                    >
                      {/* Filled and red while it is flagged, as the flag on its row is. */}
                      <Flag
                        className={
                          isFlagged ? "fill-current text-flag" : undefined
                        }
                      />
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>
                    {isFlagged ? t("reading.unflag") : t("reading.flag")}
                  </TooltipContent>
                </Tooltip>
                <ForGood
                  asking={forGood.asking}
                  onAnswer={forGood.onAnswer}
                  onClosed={forGood.onClosed}
                />
              </>
            )}

            <Tooltip>
              <TooltipTrigger asChild>
                <Button
                  variant="ghost"
                  size="icon-sm"
                  aria-label={t("reading.save")}
                  disabled={saving.status === "asking"}
                  onClick={save}
                >
                  <Download />
                </Button>
              </TooltipTrigger>
              <TooltipContent>{t("reading.save")}</TooltipContent>
            </Tooltip>

            {/* On paper, or into a file of pages: the system's own dialog, which offers both. */}
            <Tooltip>
              <TooltipTrigger asChild>
                <Button
                  variant="ghost"
                  size="icon-sm"
                  aria-label={t("reading.print")}
                  disabled={printable === null || printing === "asking"}
                  onClick={print}
                >
                  <Printer />
                </Button>
              </TooltipTrigger>
              <TooltipContent>{t("reading.print")}</TooltipContent>
            </Tooltip>
          </div>
        </div>

        {justDone.status === "failed" && (
          <p role="alert" className="mt-2 text-sm text-muted-foreground">
            {describeError(justDone.error, t)}
          </p>
        )}

        {saving.status === "saved" && (
          <p aria-live="polite" className="mt-2 text-sm text-muted-foreground">
            {t("reading.savedAs", { name: saving.name })}
          </p>
        )}

        {saving.status === "failed" && (
          <p role="alert" className="mt-2 text-sm text-muted-foreground">
            {describeError(saving.error, t)}
          </p>
        )}

        {printing === "failed" && (
          <p role="alert" className="mt-2 text-sm text-muted-foreground">
            {t("reading.printFailed")}
          </p>
        )}

        <dl className="mt-4 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
          <dt className="text-muted-foreground">{t("reading.from")}</dt>
          <dd className="min-w-0 [overflow-wrap:anywhere]">
            <Sender message={message} onWrite={writeTo} />
          </dd>

          {/* Who the message is for, and who is kept informed: each a list of its own, folded
              while it is long, and opened folded on the next message. */}
          {message.to.shown.length > 0 && (
            <>
              <dt className="text-muted-foreground">{t("reading.to")}</dt>
              <dd className="min-w-0 [overflow-wrap:anywhere]">
                <Recipients recipients={message.to} onWrite={writeTo} />
              </dd>
            </>
          )}
          {message.cc.shown.length > 0 && (
            <>
              <dt className="text-muted-foreground">{t("reading.copy")}</dt>
              <dd className="min-w-0 [overflow-wrap:anywhere]">
                <Recipients recipients={message.cc} onWrite={writeTo} />
              </dd>
            </>
          )}

          <dt className="text-muted-foreground">{t("reading.date")}</dt>
          <dd>
            <time dateTime={new Date(message.receivedAt * 1000).toISOString()}>
              {dates.format(new Date(message.receivedAt * 1000))}
            </time>
          </dd>

          {/* Whose mailbox the folders below are in, by its address, while there is more than
              one: the To line is whatever the sender wrote, and does not say. */}
          {message.mailbox !== undefined && (
            <>
              <dt className="text-muted-foreground">{t("reading.mailbox")}</dt>
              <dd className="min-w-0 [overflow-wrap:anywhere]">
                <bdi>{message.mailbox}</bdi>
              </dd>
            </>
          )}

          <dt className="text-muted-foreground">{t("reading.folders")}</dt>
          <dd>
            {/* Joined the way the language joins a list, not with an English comma. */}
            {listOf(
              language,
              message.placements.map((placement) =>
                folderName(
                  { name: placement.folderName, role: placement.folderRole },
                  t,
                ),
              ),
            )}
          </dd>
        </dl>
      </header>

      <MessageBody
        messageId={message.messageId}
        showPictures={showPictures}
        askBeforeLinks={askBeforeLinks}
        onMailLink={onWrite && writeFrom}
        onPrintable={setPrintable}
      />
    </article>
  );
}
