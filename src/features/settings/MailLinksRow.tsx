import { Mail } from "lucide-react";
import { useEffect, useState } from "react";

import { describeError, useI18n, type Translator } from "@/shared/i18n";
import {
  isCommandError,
  mailLinksShown,
  takeMailLinks,
} from "@/shared/ipc/client";
import type { AppIconDto } from "@/shared/ipc/generated/AppIconDto";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import type { MailLinksShownDto } from "@/shared/ipc/generated/MailLinksShownDto";
import { appIconPicture } from "@/shared/ui/AppIcons";
import { Button } from "@/shared/ui/primitives/button";

/** What is said under the row after its button was pressed. */
type Note =
  | { kind: "onWindows" }
  | { kind: "notTaken" }
  | { kind: "failed"; error: CommandError };

/** What the row shows when the core could not be asked at all: nothing it could act on. */
const NOT_KNOWN: MailLinksShownDto = {
  openedBy: { kind: "unknown" },
  canTake: false,
};

/**
 * The application that opens email links, at the top of the settings: its name and its icon where
 * the system gives them, and a button that makes it this one, where this copy can ask for that.
 *
 * Read from the system each time the settings open and each time the window comes forward, since
 * it is changed outside this window: in another application's settings, or in the system's own
 * page that Windows opens for the button.
 */
export function MailLinksRow({ appIcon }: { appIcon: AppIconDto }) {
  const { t } = useI18n();
  const [shown, setShown] = useState<MailLinksShownDto | null>(null);
  const [taking, setTaking] = useState(false);
  const [note, setNote] = useState<Note | null>(null);
  /** Bumped after the button's answer, which reads the system again. */
  const [asked, setAsked] = useState(0);

  useEffect(() => {
    let stillHere = true;

    const read = () => {
      mailLinksShown()
        .then((answer) => {
          if (!stillHere) return;
          setShown(answer);
          // Once the links come here, whatever was said about getting them here is over.
          if (answer.openedBy.kind === "here") setNote(null);
        })
        .catch(() => {
          if (stillHere) setShown(NOT_KNOWN);
        });
    };

    read();
    window.addEventListener("focus", read);

    return () => {
      stillHere = false;
      window.removeEventListener("focus", read);
    };
  }, [asked]);

  const take = () => {
    setTaking(true);
    setNote(null);
    takeMailLinks()
      .then((taken) => {
        if (taken === "askedTheSystem") setNote({ kind: "onWindows" });
        else if (taken === "refused") setNote({ kind: "notTaken" });
      })
      .catch((reason: unknown) => {
        setNote({
          kind: "failed",
          error: isCommandError(reason)
            ? reason
            : { code: "internal", message: "", path: null },
        });
      })
      .finally(() => {
        setTaking(false);
        setAsked((times) => times + 1);
      });
  };

  const openedBy = shown?.openedBy;
  const picture =
    openedBy?.kind === "here"
      ? appIconPicture(appIcon)
      : openedBy?.kind === "elsewhere"
        ? openedBy.icon
        : null;

  return (
    <div className="flex flex-col gap-2">
      <p className="text-sm font-medium">{t("settings.mailLinks")}</p>
      <p className="text-xs text-muted-foreground">
        {t("settings.mailLinksHint")}
      </p>

      {/* As tall before the system has answered as after, so nothing under it moves. */}
      <div className="mt-1 flex min-h-9 flex-wrap items-center gap-x-4 gap-y-2">
        {shown !== null && (
          <span className="flex min-w-0 items-center gap-2 text-sm">
            {/* A picture for an application and none for a state: beside a mail glyph, "None"
                and "Unknown" would read as the names of applications. */}
            {picture !== null ? (
              <img src={picture} alt="" className="size-7 shrink-0" />
            ) : (
              shown.openedBy.kind === "elsewhere" && (
                <span className="flex size-7 shrink-0 items-center justify-center text-muted-foreground">
                  <Mail className="size-5" aria-hidden="true" />
                </span>
              )
            )}
            <span dir="auto" className="min-w-0 truncate">
              {nameOf(shown, t)}
            </span>
          </span>
        )}

        {shown !== null && shown.canTake && shown.openedBy.kind !== "here" && (
          <Button
            type="button"
            size="sm"
            variant="outline"
            disabled={taking}
            onClick={take}
          >
            {t("settings.mailLinksTake")}
          </Button>
        )}
      </div>

      {note !== null && (
        <p
          role={note.kind === "failed" ? "alert" : "status"}
          className={`text-xs ${note.kind === "failed" ? "text-destructive" : "text-muted-foreground"}`}
        >
          {note.kind === "failed"
            ? describeError(note.error, t)
            : t(
                note.kind === "onWindows"
                  ? "settings.mailLinksOnWindows"
                  : "settings.mailLinksNotTaken",
              )}
        </p>
      )}
    </div>
  );
}

/** The application's name: the one the system gives, or a word of the catalog's where it gives none. */
function nameOf(shown: MailLinksShownDto, t: Translator): string {
  switch (shown.openedBy.kind) {
    case "here":
      return t("settings.mailLinksHere");
    case "elsewhere":
      return shown.openedBy.name ?? t("settings.mailLinksOther");
    case "nobody":
      return t("settings.mailLinksNone");
    case "unknown":
      return t("settings.mailLinksUnknown");
  }
}
