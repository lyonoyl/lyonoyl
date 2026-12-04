import { MailCheck } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { describeError, useI18n } from "@/shared/i18n";
import {
  isCommandError,
  mailLinksOffered,
  mailLinksShown,
  setAskedAboutMailLinks,
  takeMailLinks,
} from "@/shared/ipc/client";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import { Button } from "@/shared/ui/primitives/button";
import { RailButton } from "@/shared/ui/RailButton";

/** What the strip says under its buttons when "Make default" left it up. */
type Note =
  | { kind: "onWindows" }
  | { kind: "notTaken" }
  | { kind: "failed"; error: CommandError };

/**
 * A strip in the sidebar's foot offering, once, to make this the application that opens email
 * links, in the update strip's place and look.
 *
 * Whether it is due is the core's answer, asked when the strip is drawn and again each time the
 * window comes forward: a mailbox was added more than three days ago, another application or none
 * opens email links, and the offer was never answered. Either button answers it for good; the top
 * of the settings keeps the same choice for later.
 *
 * "Make default" takes it away once the links come here. Until then it stays, saying what came of
 * the press: the choice waits in the system's own page, as on Windows, or the links did not come
 * here. Each time the window comes forward it asks whether they have since, which is how a choice
 * made in that page reaches it.
 *
 * It waits while the update strip shows, which stands in the same place, and while the settings
 * are in front, which offer the same thing at their top; it asks again once it stops waiting, so an
 * answer given there is not offered again here.
 */
export function MailLinksOffer({
  className = "",
  folded = false,
  waiting = false,
  onUnfold,
}: {
  /** Where it stands in the foot, which the foot decides: a line of its own, above the rest. */
  className?: string;
  /**
   * Drawn in the folded sidebar: a mark whose hint asks what the strip would, and whose press opens
   * the sidebar, where the strip's buttons are.
   */
  folded?: boolean;
  /** Whether something else holds its place, which it draws nothing beside. */
  waiting?: boolean;
  onUnfold?: () => void;
}) {
  const { t } = useI18n();
  const [offered, setOffered] = useState(false);
  /** Whether one of its buttons was pressed, which shuts both until the core has the answer. */
  const [answering, setAnswering] = useState(false);
  const [note, setNote] = useState<Note | null>(null);
  /**
   * Whether the offer was answered here. The window comes forward again when the system's own
   * question about it closes, and the core may not have written the answer down by then: an offer
   * asked for at that moment would come back under the person who just answered it. From then on
   * what is asked is whether the links have come here.
   */
  const answered = useRef(false);

  useEffect(() => {
    if (waiting) return;
    let stillHere = true;

    const ask = () => {
      if (answered.current) {
        mailLinksShown()
          .then((shown) => {
            if (stillHere && shown.openedBy.kind === "here") setOffered(false);
          })
          .catch(() => {
            /* Left as it is: what it says is still what came of the press. */
          });
        return;
      }

      mailLinksOffered()
        .then((due) => {
          if (stillHere && !answered.current) setOffered(due);
        })
        .catch(() => {
          /* An offer nobody asked for says nothing when it cannot be worked out. */
        });
    };

    ask();
    window.addEventListener("focus", ask);

    return () => {
      stillHere = false;
      window.removeEventListener("focus", ask);
      // Asked again once nothing holds its place: what was due before may have been answered since.
      setOffered(false);
    };
  }, [waiting]);

  if (!offered || waiting) return null;

  const take = () => {
    answered.current = true;
    setAnswering(true);
    setNote(null);
    takeMailLinks()
      .then((taken) => {
        if (taken === "done") setOffered(false);
        else
          setNote({
            kind: taken === "askedTheSystem" ? "onWindows" : "notTaken",
          });
      })
      .catch((reason: unknown) => {
        setNote({
          kind: "failed",
          error: isCommandError(reason)
            ? reason
            : { code: "internal", message: "", path: null },
        });
      })
      .finally(() => setAnswering(false));
  };

  const decline = () => {
    answered.current = true;
    setAnswering(true);
    setAskedAboutMailLinks(true)
      .catch(() => {
        /* Not written down, it is offered again on another day; the settings keep the choice. */
      })
      .finally(() => {
        setOffered(false);
        setAnswering(false);
      });
  };

  if (folded) {
    return (
      <div role="status" className={className}>
        <RailButton
          label={t("mailLinks.offer")}
          tone="news"
          onClick={() => onUnfold?.()}
        >
          <MailCheck />
        </RailButton>
      </div>
    );
  }

  return (
    <div
      role="status"
      className={`flex flex-col gap-2 rounded-md border border-primary/30 bg-primary/10 px-2 py-2 ${className}`}
    >
      <span className="text-xs leading-snug">{t("mailLinks.offer")}</span>
      {/* The second button goes under the first where a language's words leave no room beside it. */}
      <div className="flex flex-wrap gap-1.5">
        <Button
          type="button"
          size="xs"
          disabled={answering}
          onClick={take}
        >
          {t("mailLinks.take")}
        </Button>
        <Button
          type="button"
          size="xs"
          variant="ghost"
          disabled={answering}
          onClick={decline}
        >
          {t("mailLinks.decline")}
        </Button>
      </div>
      {/* Under the buttons, which stay: "Make default" may be pressed again, and "No thanks" puts
          the strip away. Said by the strip, which is read out as it changes; a failure is said at
          once. */}
      {note !== null && (
        <p
          role={note.kind === "failed" ? "alert" : undefined}
          className={`text-xs leading-snug ${note.kind === "failed" ? "text-destructive" : ""}`}
        >
          {note.kind === "failed"
            ? describeError(note.error, t)
            : t(
                note.kind === "onWindows"
                  ? "mailLinks.onWindows"
                  : "mailLinks.notTaken",
              )}
        </p>
      )}
    </div>
  );
}
