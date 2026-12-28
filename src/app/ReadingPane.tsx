import { useEffect, useRef, useState } from "react";

import type { Answer } from "@/entities/message";
import type { Choice } from "@/features/message-list/choosing/chosen";
import { ChosenMessages } from "@/features/message-list/choosing/ChosenMessages";
import type { Filed } from "@/features/message-list/filing/filed";
import { LEAVING_MS } from "@/features/message-list/rows/rows";
import { MessageReader } from "@/features/message-reader/MessageReader";
import { SentHereReader } from "@/features/message-reader/SentHereReader";
import { WhatChanged } from "@/features/updates/WhatChanged";
import { onPrintAsked, setMenuPrintOffered } from "@/shared/ipc/client";
import type { ChosenDto } from "@/shared/ipc/generated/ChosenDto";
import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";
import type { SentHereDto } from "@/shared/ipc/generated/SentHereDto";
import type { ShowPicturesDto } from "@/shared/ipc/generated/ShowPicturesDto";
import type { WhatChangedDto } from "@/shared/ipc/generated/WhatChangedDto";
import { printsTheMessage, type Asked } from "@/shared/ui/keys";

/**
 * The place a message is read in, and the message leaving it.
 *
 * The reader is drawn under a key, and keeps it from one message to the next as somebody reads.
 * When the message in it is archived, thrown away or moved, that copy of the reader keeps its key
 * and the message it shows, and slides out over a new one under the next key, which reads the
 * next message — or says there is none — underneath. Kept whole, the message leaves as it was
 * drawn, with nothing read again for the sake of a movement, and it leaves with its row in the
 * list, in the same time.
 *
 * After an update, what changed stands here in place of the line asking for a message, until it is
 * closed, and gives way to any message opened meanwhile.
 *
 * While several messages are selected in the list, nothing is read: what can be done to all of
 * them stands here instead, over what changed as well.
 *
 * The message read here is the one printed, by the key every application prints with and by the
 * menu bar's Print, while its body is drawn and nothing covers the window.
 */
export function ReadingPane({
  sentHere,
  sentFrom,
  opened,
  filed,
  asked,
  onReply,
  onForward,
  onWrite,
  onFlag,
  onFiled,
  nothingToChoose,
  showPictures,
  askBeforeLinks,
  changed,
  onChangesSeen,
  choice,
  covered,
}: {
  /** A message sent from this device, shown in the reader's place before it is read back. */
  sentHere: SentHereDto | null;
  /** The account the folder for sent mail being shown belongs to. */
  sentFrom: string | null;
  opened: {
    messageId: string;
    folderId: FolderIdDto | null;
    /** Whether it is flagged, once the list has said. */
    flagged?: boolean;
  } | null;
  /** The last message filed away anywhere in the window: by the reader, or by the list. */
  filed: Filed | null;
  /** What a key asked of the message being read, or of the several selected, a new one each time. */
  asked: Asked | null;
  onReply: (answer: Answer) => void;
  onForward: (forward: Answer) => void;
  /** Opens the new message a mail link followed in the message being read asks for. */
  onWrite: (answer: Answer) => void;
  /** Flags the message being read, or takes its flag off. */
  onFlag: (one: ChosenDto & { flagged: boolean }) => void;
  onFiled: (what: Filed) => void;
  /** Whether the list beside it holds nothing, and what of: nothing at all, or nothing unread. */
  nothingToChoose: false | "nothing" | "nothingUnread";
  showPictures: ShowPicturesDto;
  /** Whether every link in a message is asked about before it opens, or only one that pretends. */
  askBeforeLinks: boolean;
  /** What changed in the version now running, until it is closed; `null` on every other start. */
  changed: WhatChangedDto | null;
  /** Closes what changed for good. */
  onChangesSeen: () => void;
  /** Several messages selected in the list, while they are. */
  choice: Choice | null;
  /** Whether a panel covers the window, under which nothing is printed. */
  covered: boolean;
}) {
  const key = useRef(0);
  /** Bumped when somebody asks for the message being read on paper. */
  const [printAsked, setPrintAsked] = useState(0);
  /** Whether the reader on screen holds a message a page can be printed from. */
  const [printable, setPrintable] = useState(false);
  const printOffered = printable && !covered;
  const [leaving, setLeaving] = useState<{
    key: number;
    messageId: string;
    folderId: FolderIdDto | null;
    /** Whether it was flagged when it left, so it leaves as it was drawn. */
    flagged?: boolean;
    /** What a key had asked of it when it left, so a key pressed now is not its. */
    asked: Asked | null;
    /** What it was asked to print when it left, for the same reason. */
    askedPrint: number;
  } | null>(null);
  /**
   * The filing last weighed, so a window drawn again over the same one does not weigh it twice.
   * One that happened before this was drawn — the pane goes while a screen stands in front of it —
   * is not weighed at all: its message left while nobody was looking.
   */
  const weighed = useRef<Filed | null>(filed);

  // A filing of the message being read takes it out of here. Marking it read does not: it is still
  // where it was. Weighed after the window has drawn the filing, which is when the list chooses
  // the next message, so the copy of the reader that leaves is the one that was on the screen.
  useEffect(() => {
    if (filed === null || filed === weighed.current) return;
    weighed.current = filed;
    if (filed.what === "read" || opened?.messageId !== filed.messageId) return;
    // The same message open from another folder, where it has not moved: a notification's button
    // files the copy in the inbox whatever the window shows.
    if (opened.folderId !== null && opened.folderId !== filed.folderId) return;

    setLeaving({
      key: key.current,
      messageId: opened.messageId,
      folderId: opened.folderId,
      flagged: opened.flagged,
      asked,
      askedPrint: printAsked,
    });
    key.current += 1;
    // Only a filing is weighed; what is open and what was asked are read as they stand then.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [filed]);

  // The key, wherever the window has a message to print and nothing covers it, the field with the
  // focus included: it prints the message, as in every mail application. Pressed again while it
  // is held down, it asks nothing more.
  useEffect(() => {
    if (!printOffered) return;

    const press = (event: KeyboardEvent) => {
      if (!printsTheMessage(event)) return;
      event.preventDefault();
      if (!event.repeat) setPrintAsked((asked) => asked + 1);
    };
    window.addEventListener("keydown", press);
    return () => window.removeEventListener("keydown", press);
  }, [printOffered]);

  // The menu bar's Print, offered while the key is, and heard while it is offered.
  useEffect(() => {
    let stopListening: (() => void) | null = null;
    let listening = true;

    void setMenuPrintOffered(printOffered).catch(() => {
      /* Not told, the item keeps what it last showed until the next change. */
    });
    if (printOffered) {
      void onPrintAsked(() => setPrintAsked((asked) => asked + 1))
        .then((stop) => {
          if (listening) stopListening = stop;
          else stop();
        })
        .catch(() => {
          /* Without the listener the item does nothing; the key and the button still print. */
        });
    }

    return () => {
      listening = false;
      stopListening?.();
    };
  }, [printOffered]);
  useEffect(
    () => () => {
      void setMenuPrintOffered(false).catch(() => {});
    },
    [],
  );

  // Gone once it has slid out, at the moment its row in the list has.
  useEffect(() => {
    if (leaving === null) return;

    const gone = window.setTimeout(() => setLeaving(null), LEAVING_MS);
    return () => window.clearTimeout(gone);
  }, [leaving]);

  // Several selected stand here before a message sent from this device does: the list has stopped
  // reading anything, and Delete pressed now throws away every one of them, which is what this
  // pane has to say is selected.
  if (sentHere !== null && choice === null) {
    return (
      <section className="flex min-h-0 flex-1 flex-col">
        <SentHereReader
          sent={sentHere}
          accountId={sentFrom}
          askBeforeLinks={askBeforeLinks}
          onWrite={onWrite}
        />
      </section>
    );
  }

  return (
    <section className="relative flex min-h-0 flex-1 flex-col overflow-hidden">
      {[
        // The one leaving, over the one underneath and out of reach: nothing in it is read aloud,
        // pressed or answered while it goes. Not drawn at all for somebody who asked for less
        // motion, who is shown what comes next at once.
        ...(leaving === null
          ? []
          : [
              <div
                key={leaving.key}
                aria-hidden="true"
                inert
                data-leaving=""
                style={{ animationDuration: `${LEAVING_MS}ms` }}
                className="absolute inset-0 z-10 flex flex-col bg-background animate-out fade-out-0 slide-out-to-right fill-mode-forwards motion-reduce:hidden rtl:slide-out-to-left"
              >
                <MessageReader
                  messageId={leaving.messageId}
                  folderId={leaving.folderId}
                  flagged={leaving.flagged}
                  asked={leaving.asked}
                  onReply={() => {}}
                  askedToPrint={leaving.askedPrint}
                  onFiled={() => {}}
                  nothingToChoose={false}
                  showPictures={showPictures}
                  // Every link is asked about in the message on its way out: it hears of one
                  // followed underneath too, and two readers would open it twice.
                  askBeforeLinks
                />
              </div>,
            ]),
        <div key={key.current} className="flex min-h-0 flex-1 flex-col">
          {choice !== null ? (
            <ChosenMessages choice={choice} asked={asked} />
          ) : changed !== null && opened === null ? (
            <WhatChanged changed={changed} onClose={onChangesSeen} />
          ) : (
            <MessageReader
              // Nothing while the message leaving is still the one chosen: the list chooses the
              // next a moment later, and reading the one on its way out again, underneath itself,
              // would be work for a picture nobody sees.
              messageId={
                leaving !== null && leaving.messageId === opened?.messageId
                  ? null
                  : (opened?.messageId ?? null)
              }
              folderId={opened?.folderId ?? null}
              flagged={opened?.flagged}
              asked={asked}
              onReply={onReply}
              onForward={onForward}
              onWrite={onWrite}
              onFlag={onFlag}
              askedToPrint={printAsked}
              onPrintable={setPrintable}
              onFiled={onFiled}
              nothingToChoose={nothingToChoose}
              showPictures={showPictures}
              askBeforeLinks={askBeforeLinks}
            />
          )}
        </div>,
      ]}
    </section>
  );
}
