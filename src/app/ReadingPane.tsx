import { useEffect, useRef, useState } from "react";

import type { Answer } from "@/entities/message";
import type { Choice } from "@/features/message-list/chosen";
import { ChosenMessages } from "@/features/message-list/ChosenMessages";
import type { Filed } from "@/features/message-list/filed";
import { LEAVING_MS } from "@/features/message-list/rows";
import { MessageReader } from "@/features/message-reader/MessageReader";
import { SentHereReader } from "@/features/message-reader/SentHereReader";
import { WhatChanged } from "@/features/updates/WhatChanged";
import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";
import type { SentHereDto } from "@/shared/ipc/generated/SentHereDto";
import type { ShowPicturesDto } from "@/shared/ipc/generated/ShowPicturesDto";
import type { WhatChangedDto } from "@/shared/ipc/generated/WhatChangedDto";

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
 */
export function ReadingPane({
  sentHere,
  sentFrom,
  opened,
  filed,
  answerAsked,
  answerAllAsked,
  onReply,
  forwardAsked,
  throwAwayAsked,
  onForward,
  onWrite,
  onFiled,
  nothingToChoose,
  showPictures,
  changed,
  onChangesSeen,
  choice,
}: {
  /** A message sent from this device, shown in the reader's place before it is read back. */
  sentHere: SentHereDto | null;
  /** The account the folder for sent mail being shown belongs to. */
  sentFrom: string | null;
  opened: { messageId: string; folderId: FolderIdDto | null } | null;
  /** The last message filed away anywhere in the window: by the reader, or by the list. */
  filed: Filed | null;
  answerAsked: number;
  answerAllAsked: number;
  onReply: (answer: Answer) => void;
  forwardAsked: number;
  throwAwayAsked: number;
  onForward: (forward: Answer) => void;
  /** Opens the new message a mail link followed in the message being read asks for. */
  onWrite: (answer: Answer) => void;
  onFiled: (what: Filed) => void;
  /** Whether the list beside it holds nothing, and what of: nothing at all, or nothing unread. */
  nothingToChoose: false | "nothing" | "nothingUnread";
  showPictures: ShowPicturesDto;
  /** What changed in the version now running, until it is closed; `null` on every other start. */
  changed: WhatChangedDto | null;
  /** Closes what changed for good. */
  onChangesSeen: () => void;
  /** Several messages selected in the list, while they are. */
  choice: Choice | null;
}) {
  const key = useRef(0);
  const [leaving, setLeaving] = useState<{
    key: number;
    messageId: string;
    folderId: FolderIdDto | null;
    /** What it was asked to answer when it left, so a key pressed now is not its. */
    asked: number;
    /** What it was asked to pass on when it left, for the same reason. */
    askedOn: number;
    /** What it was asked to answer everybody on when it left, for the same reason. */
    askedAll: number;
    /** What it was asked to throw away when it left, for the same reason. */
    askedAway: number;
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
      asked: answerAsked,
      askedOn: forwardAsked,
      askedAll: answerAllAsked,
      askedAway: throwAwayAsked,
    });
    key.current += 1;
    // Only a filing is weighed; what is open and what was asked are read as they stand then.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [filed]);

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
                  onReply={() => {}}
                  askedToAnswer={leaving.asked}
                  askedToAnswerAll={leaving.askedAll}
                  askedToForward={leaving.askedOn}
                  askedToThrowAway={leaving.askedAway}
                  onFiled={() => {}}
                  nothingToChoose={false}
                  showPictures={showPictures}
                />
              </div>,
            ]),
        <div key={key.current} className="flex min-h-0 flex-1 flex-col">
          {choice !== null ? (
            <ChosenMessages choice={choice} askedToThrowAway={throwAwayAsked} />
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
              onReply={onReply}
              askedToAnswer={answerAsked}
              askedToAnswerAll={answerAllAsked}
              onForward={onForward}
              onWrite={onWrite}
              askedToForward={forwardAsked}
              askedToThrowAway={throwAwayAsked}
              onFiled={onFiled}
              nothingToChoose={nothingToChoose}
              showPictures={showPictures}
            />
          )}
        </div>,
      ]}
    </section>
  );
}
