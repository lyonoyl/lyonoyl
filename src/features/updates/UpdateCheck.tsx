import { CircleCheck, Loader2 } from "lucide-react";
import { useEffect, useLayoutEffect, useRef, useState } from "react";

import { useI18n } from "@/shared/i18n";
import { lookForAnUpdate } from "@/shared/ipc/client";
import { Button } from "@/shared/ui/primitives/button";

import { handToTheStrip, useStripOffer } from "./stripOffer";

/** Where a check asked for here stands. */
type Checking =
  | { at: "idle" }
  | { at: "asking" }
  | { at: "upToDate" }
  | { at: "failed" }
  | { at: "found"; version: string };

/**
 * The About panel's line about updates: a check a person asks for, and what it found.
 *
 * Nothing is asked until somebody presses: opening the panel is not asking the project anything,
 * and a copy told never to look on its own looks only when told to. What a check finds goes to the
 * strip in the sidebar, which is where an update is installed, and the line says so. While the strip
 * offers a version already, the line names it instead of offering to look again; while one comes
 * down or waits for a restart, or an install failed, the strip says everything and the line says
 * nothing.
 *
 * Drawn only for a copy that updates itself: a build from a plain checkout is updated by building it
 * again, and a check there would answer *up to date* about a copy nothing updates.
 */
export function UpdateCheck() {
  const { t } = useI18n();
  const inTheStrip = useStripOffer();
  const [checking, setChecking] = useState<Checking>({ at: "idle" });
  const asking = checking.at === "asking";

  // An answer that arrives after the panel has gone still reaches the strip; only this line is gone.
  const here = useRef(true);
  useEffect(
    () => () => {
      here.current = false;
    },
    [],
  );

  const button = useRef<HTMLButtonElement>(null);
  const line = useRef<HTMLParagraphElement>(null);
  const focusFollows = useRef(false);

  const check = () => {
    if (asking) return;
    focusFollows.current = document.activeElement === button.current;
    setChecking({ at: "asking" });
    lookForAnUpdate(true)
      .then((offered) => {
        if (offered !== null) handToTheStrip(offered);
        if (!here.current) return;
        setChecking(
          offered === null
            ? { at: "upToDate" }
            : { at: "found", version: offered.version },
        );
      })
      .catch(() => {
        if (here.current) setChecking({ at: "failed" });
      });
  };

  // The line that takes the button's place takes its focus too: left on a button that is gone, the
  // focus would fall out of the panel, and Escape would no longer reach it.
  useLayoutEffect(() => {
    if (!focusFollows.current || line.current === null) return;
    focusFollows.current = false;
    line.current.focus({ preventScroll: true });
  });

  if (inTheStrip?.at === "installing") return null;

  const out =
    inTheStrip?.at === "offering"
      ? inTheStrip.version
      : checking.at === "found"
        ? checking.version
        : null;
  if (out !== null) {
    return (
      <p ref={line} tabIndex={-1} role="status" className="text-sm outline-none">
        {t("about.updateOut", { version: out })}
      </p>
    );
  }

  return (
    <div className="flex flex-col items-center gap-2">
      {checking.at === "upToDate" && (
        <p role="status" className="flex items-center gap-2 text-sm">
          <CircleCheck
            aria-hidden="true"
            className="size-4 shrink-0 text-primary"
          />
          {t("about.upToDate")}
        </p>
      )}
      {checking.at === "failed" && (
        <p role="alert" className="text-sm text-destructive">
          {t("about.checkFailed")}
        </p>
      )}
      {/* The sign stays until the answer, and the words say the same as the sign. Not disabled
          while it waits, which would take the focus off it: a press then does nothing. */}
      <Button
        ref={button}
        variant="outline"
        size="sm"
        aria-busy={asking || undefined}
        onClick={check}
      >
        {asking && (
          <Loader2
            aria-hidden="true"
            className="animate-spin motion-reduce:animate-none"
          />
        )}
        {t(
          asking
            ? "about.checking"
            : checking.at === "failed"
              ? "about.checkAgain"
              : "about.checkForUpdates",
        )}
      </Button>
    </div>
  );
}
