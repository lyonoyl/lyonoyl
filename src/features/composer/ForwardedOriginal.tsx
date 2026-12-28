import { useEffect, useRef, useState } from "react";

import { answerFromLink, type Answer } from "@/entities/message";
import { useI18n } from "@/shared/i18n";
import {
  closeMessageBody,
  onMessageLink,
  openOriginalBody,
  whatTheWindowWears,
  writeFromLink,
} from "@/shared/ipc/client";
import type { MessageBodyDto } from "@/shared/ipc/generated/MessageBodyDto";
import { LinkConfirmation } from "@/shared/ui/LinkConfirmation";
import { MessageFrame } from "@/shared/ui/MessageFrame";
import { useLinkQuestion } from "@/shared/ui/useLinkQuestion";

/**
 * The message being passed on in its own form, drawn beneath what is being written.
 *
 * Drawn as the reader draws a message: in a frame that runs nothing and reaches nothing, from a page
 * the core serves under a name of its own, with nothing from the web. Nothing in it is changed here,
 * and what is drawn is what goes: its markup never reaches the window, which knows it by a token.
 * When it cannot be drawn, nothing is drawn in its place: the message still goes whole beneath what
 * is written.
 */
export function ForwardedOriginal({
  token,
  fromAccount,
  askBeforeLinks = true,
  onWrite,
}: {
  token: string;
  /** The account the message being passed on came to, which a mail link in it writes from. */
  fromAccount: string | null;
  /** Whether every link in it is asked about before it opens, or only one that pretends. */
  askBeforeLinks?: boolean;
  /** Told when somebody followed a mail link in it, with the new message the link asks for. */
  onWrite?: (answer: Answer) => void;
}) {
  const { t } = useI18n();
  const [shown, setShown] = useState<"asking" | "refused" | MessageBodyDto>(
    "asking",
  );
  const { asked, follow, onCancel, onFailed } = useLinkQuestion(askBeforeLinks);
  /** The name the frame fetches from, and what is let go of. */
  const showing = useRef<string | null>(null);

  useEffect(() => {
    let active = true;

    openOriginalBody(token, whatTheWindowWears())
      .then((body) => {
        // Answered after the composer had gone, or moved on to another: nothing will show it.
        if (!active) {
          void closeMessageBody(body.name).catch(() => {});
          return;
        }
        showing.current = body.name;
        setShown(
          body.kind === "html" || body.kind === "plainText" ? body : "refused",
        );
      })
      .catch(() => {
        if (active) setShown("refused");
      });

    return () => {
      active = false;
      const name = showing.current;
      showing.current = null;
      if (name !== null) {
        void closeMessageBody(name).catch(() => {
          /* The store holds a few and drops the quietest. */
        });
      }
    };
  }, [token]);

  /** Held aside, so the listener below is set up once. */
  const writing = useRef({ fromAccount, onWrite });
  useEffect(() => {
    writing.current = { fromAccount, onWrite };
  });

  // A link in the message was followed. The frame cannot go anywhere, so it asked. Nothing else
  // that listens is drawn while a composer is (`showing` in `App.tsx`), so the question is this
  // frame's. A mail link is not asked about: it opens the new message it asks for.
  useEffect(() => {
    let active = true;
    let stop: (() => void) | null = null;

    onMessageLink((link) => {
      if (!active) return;
      const { fromAccount, onWrite } = writing.current;
      if (!link.mailto || !onWrite) return follow(link);
      writeFromLink(link.name)
        .then((mail) => onWrite(answerFromLink(mail, fromAccount)))
        .catch(() => {
          /* A link the core no longer holds for this message writes nothing. */
        });
    })
      .then((unlisten) => {
        if (active) stop = unlisten;
        else unlisten();
      })
      .catch(() => {
        /* Without the listener a link does nothing, which is the safe direction. */
      });

    return () => {
      active = false;
      stop?.();
    };
  }, [follow]);

  return (
    <>
      {asked && (
        <LinkConfirmation
          asked={asked}
          onCancel={onCancel}
          onFailed={onFailed}
        />
      )}
      {shown === "refused" ? null : (
        <MessageFrame
          title={t("compose.original")}
          url={shown === "asking" ? undefined : shown.url}
          className="min-h-64 w-full flex-[2] rounded-md border border-input bg-white dark:bg-neutral-900"
        />
      )}
    </>
  );
}
