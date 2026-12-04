import { useEffect, useRef } from "react";

import { answerFromLink, type Answer } from "@/entities/message";
import { onMailLinkArrived, takeArrivedMailLink } from "@/shared/ipc/client";

/**
 * Opens a new message for a mail link the system handed over: one followed in a browser or in
 * another application, with this one chosen to open them.
 *
 * Drawn only while there is an account to write from and nothing covers the window. A link handed
 * over before then—the one this application was started for, or one followed while it was still
 * welcoming somebody—is kept by the core and taken the moment this is drawn; one followed later is
 * heard of and taken the same way. Written from the first account that can send, which the composer
 * picks for a message that names no account.
 */
export function MailLinksArriving({
  onArrived,
}: {
  onArrived: (answer: Answer) => void;
}) {
  /** Held aside, so the window drawing this again does not listen again. */
  const arrived = useRef(onArrived);
  useEffect(() => {
    arrived.current = onArrived;
  });

  useEffect(() => {
    let active = true;
    let stop: (() => void) | null = null;

    const take = () => {
      // Gone, it takes nothing: what the core keeps is taken by whatever is drawn next.
      if (!active) return;
      takeArrivedMailLink()
        .then((link) => {
          if (active && link !== null) arrived.current(answerFromLink(link, null));
        })
        .catch(() => {
          /* What could not be taken opens nothing; the next link is taken as it comes. */
        });
    };

    // Taken once the listener is in place, so a link handed over before it, or while it was being
    // put there, is taken all the same.
    onMailLinkArrived(take)
      .then((unlisten) => {
        if (!active) return unlisten();
        stop = unlisten;
        take();
      })
      .catch(take);

    return () => {
      active = false;
      stop?.();
    };
  }, []);

  return null;
}
