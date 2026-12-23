import { CircleArrowUp } from "lucide-react";
import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";

import {
  installTheUpdate,
  lookForAnUpdate,
  onInstallFromANotice,
  onUpdateComing,
  onUpdatePutting,
  restartIntoTheNewVersion,
  tellOfAnUpdate,
} from "@/shared/ipc/client";
import type { OfferedDto } from "@/shared/ipc/generated/OfferedDto";
import { useI18n, type Translator } from "@/shared/i18n";
import type { TranslationKey } from "@/shared/i18n/catalog";
import { inRoundNumbers } from "@/shared/ui/bytes";
import { Button } from "@/shared/ui/primitives/button";
import { RailButton } from "@/shared/ui/RailButton";

import {
  onHandedToTheStrip,
  sayWhatTheStripOffers,
  type StripOffer,
} from "./stripOffer";

/**
 * What the strip is doing, which is what decides what it says.
 *
 * `hidden` is not the same as `idle`: somebody who pressed *Hide this* is not asked again for this
 * version, and somebody who has not been offered anything has nothing to hide. Collapsing the two
 * would turn *no update* into *an update you dismissed*, and the strip would never come back. What
 * was hidden is kept, for a notice whose *Install* somebody presses after all.
 */
type Doing =
  | { at: "nothing" }
  | { at: "offered"; offered: OfferedDto }
  | { at: "hidden"; offered: OfferedDto }
  | { at: "coming"; offered: OfferedDto; soFar: number; whole: number | null }
  | { at: "putting"; offered: OfferedDto }
  | { at: "ready"; offered: OfferedDto }
  | { at: "failed"; offered: OfferedDto; why: TranslationKey };

/**
 * A strip in the sidebar's foot saying a newer version is out.
 *
 * It asks nothing: whether this copy looks for a newer version is answered on the onboarding and in
 * the settings, and in no third place.
 *
 * It draws nothing at all when there is nothing to say — the same rule the activity line beside it
 * lives by. A corner that announces *you are up to date* all day is a corner people stop reading,
 * and then it is not there for the day it matters.
 *
 * **What it finds on its own, it has the core tell of** to somebody looking at something else, in a
 * notice whose *Install* is this strip's own: pressed, it installs here, with the bar and the
 * restart, as the strip's button does.
 *
 * **On a background that stands out, and not the one a selected folder wears.** `bg-accent` and
 * `bg-muted` are the same value in this palette, and `bg-muted` is what a chosen mailbox already
 * carries — so an announcement wearing it would be pixel-identical to whichever folder somebody
 * happened to click.
 */
export function UpdateStrip({
  className = "",
  folded = false,
  onUnfold,
  onShowing,
}: {
  /** Where it stands in the foot, which the foot decides: a line of its own, above the rest. */
  className?: string;
  /**
   * Drawn in the folded sidebar: a mark whose hint says what the strip would, and whose press
   * opens the sidebar, where the strip's buttons are. Hidden there instead, an offer and a
   * finished download would wait unseen for as long as somebody keeps the sidebar folded.
   */
  folded?: boolean;
  onUnfold?: () => void;
  /** Told whether it is showing, for what waits for its place in the foot. */
  onShowing?: (showing: boolean) => void;
}) {
  const { t, language } = useI18n();
  const [doing, drawDoing] = useState<Doing>({ at: "nothing" });

  // What it is doing as the answers, the events and the notice's press below find it, kept with
  // every change rather than once it is drawn: a press landing between the two would find the
  // answer before.
  const doingNow = useRef<Doing>(doing);
  const setDoing = useCallback((next: Doing | ((was: Doing) => Doing)) => {
    doingNow.current =
      typeof next === "function" ? next(doingNow.current) : next;
    drawDoing(doingNow.current);
  }, []);

  // Held in a ref as well, because the listener below is set up once and would otherwise close over
  // the state as it was when it was made.
  const going = useRef(false);

  // The words of the language shown, as the answer below finds them: it is set up once. Kept
  // before the drawing, so no answer lands between a language chosen and its words.
  const tNow = useRef(t);
  useLayoutEffect(() => {
    tNow.current = t;
  }, [t]);

  useEffect(() => {
    let stillHere = true;

    /**
     * Quietly, and without saying anything if it fails: nobody asked.
     *
     * Asked again while the window stays open, because a window somebody leaves up for a fortnight
     * would otherwise never hear about anything. **This is not how often the project is asked** —
     * that is decided below the window, which writes down when it last looked and refuses to look
     * again for a day. What this interval sets is how soon after that day passes the strip notices.
     */
    const ask = () => {
      lookForAnUpdate(false)
        .then((offered) => {
          if (!stillHere || offered === null) return;
          // Never over something already happening. Somebody watching a download would otherwise
          // see the bar replaced by the offer it came from.
          if (doingNow.current.at !== "nothing") return;
          setDoing((was) =>
            was.at === "nothing" ? { at: "offered", offered } : was,
          );
          // Found on its own, so the core is asked to tell of it outside the window too. Never over
          // a version somebody hid: they were asked already.
          tellOfAnUpdate(
            offered.version,
            tNow.current("notify.updateOut", { version: offered.version }),
            tNow.current("notify.install"),
          ).catch(() => {
            /* Nobody asked for a notice, so one that could not be decided on says nothing. */
          });
        })
        .catch(() => {
          /* A check nobody started reports nothing. */
        });
    };

    ask();
    const again = setInterval(ask, 60 * 60 * 1000);

    return () => {
      stillHere = false;
      clearInterval(again);
    };
  }, []);

  useEffect(() => {
    let stop: (() => void) | null = null;
    let stillHere = true;

    onUpdateComing((how) => {
      if (!going.current) return;
      setDoing((was) =>
        was.at === "coming"
          ? { ...was, soFar: how.soFar, whole: how.whole }
          : was,
      );
    })
      .then((off) => {
        if (stillHere) stop = off;
        else off();
      })
      .catch(() => {
        /* Without it the bar does not move; the install still finishes. */
      });

    return () => {
      stillHere = false;
      stop?.();
    };
  }, []);

  useEffect(() => {
    let stop: (() => void) | null = null;
    let stillHere = true;

    onUpdatePutting(() => {
      if (!going.current) return;
      setDoing((was) =>
        was.at === "coming" ? { at: "putting", offered: was.offered } : was,
      );
    })
      .then((off) => {
        if (stillHere) stop = off;
        else off();
      })
      .catch(() => {
        /* The bar stays where it was; the install still finishes. */
      });

    return () => {
      stillHere = false;
      stop?.();
    };
  }, []);

  // A version somebody found by asking, in the About panel, is offered here as one found on the
  // timer is, and over one they hid: this time they asked. Never over something already happening.
  useEffect(
    () =>
      onHandedToTheStrip((offered) =>
        setDoing((was) =>
          was.at === "nothing" || was.at === "hidden"
            ? { at: "offered", offered }
            : was,
        ),
      ),
    [],
  );

  // What the About panel reads of it, and nothing once the strip is gone.
  useEffect(() => {
    sayWhatTheStripOffers(offerOf(doing));
  }, [doing]);
  useEffect(() => () => sayWhatTheStripOffers(null), []);

  const install = useCallback((offered: OfferedDto) => {
    going.current = true;
    setDoing({ at: "coming", offered, soFar: 0, whole: offered.bytes });

    installTheUpdate()
      .then((what) => {
        going.current = false;
        // The command asks the project again rather than installing what this window was shown
        // minutes ago, so "there is nothing newer after all" is an ordinary answer. Saying
        // "installed" over it would tell somebody their application had been replaced when nothing
        // was even fetched.
        setDoing(
          what === "swapped" ? { at: "ready", offered } : { at: "nothing" },
        );
      })
      .catch((reason: unknown) => {
        going.current = false;
        // Somebody who dismissed the system's question for their password stopped the install
        // themselves: nothing was replaced, and the version is still on offer.
        setDoing(
          codeOf(reason) === "cancelled"
            ? { at: "offered", offered }
            : { at: "failed", offered, why: whyOf(reason) },
        );
      });
  }, []);

  // Install pressed on the notice the core showed: what the strip offers is installed as its own
  // button installs it, a version somebody hid as well, since they asked for it after all, and one
  // whose install failed as Try again does. While one comes down, goes in, or waits for a restart,
  // or with nothing on offer, the press brought the window forward and the strip says the rest.
  useEffect(() => {
    let stop: (() => void) | null = null;
    let stillHere = true;

    onInstallFromANotice(() => {
      const now = doingNow.current;
      if (now.at === "offered" || now.at === "hidden" || now.at === "failed")
        install(now.offered);
    })
      .then((off) => {
        if (stillHere) stop = off;
        else off();
      })
      .catch(() => {
        /* Without it the notice's Install only brings the window forward; the strip's own works. */
      });

    return () => {
      stillHere = false;
      stop?.();
    };
  }, [install]);

  const size = (bytes: number) => inRoundNumbers(String(bytes), language, t);
  const says = said(doing, size, t);
  const showing = says !== null;

  const tellShowing = useRef(onShowing);
  useEffect(() => {
    tellShowing.current = onShowing;
  });
  useEffect(() => {
    tellShowing.current?.(showing);
  }, [showing]);

  if (says === null) return null;

  if (folded) {
    return (
      <div role="status" className={className}>
        <RailButton label={says} tone="news" onClick={() => onUnfold?.()}>
          <CircleArrowUp />
        </RailButton>
      </div>
    );
  }

  return (
    <div
      role="status"
      className={`flex flex-col gap-2 rounded-md border border-primary/30 bg-primary/10 px-2 py-2 ${className}`}
    >
      <span className="text-xs leading-snug">{says}</span>

      {doing.at === "offered" && (
        <div className="flex gap-1.5">
          <Button
            type="button"
            size="xs"
            onClick={() => install(doing.offered)}
          >
            {t("update.install")}
          </Button>
          <Button
            type="button"
            size="xs"
            variant="ghost"
            onClick={() => setDoing({ at: "hidden", offered: doing.offered })}
          >
            {t("update.dismiss")}
          </Button>
        </div>
      )}

      {/* A real bar where the size is known, and the count above where it is not. A bar drawn
        against a total nobody gave would be a bar that means nothing. */}
      {doing.at === "coming" && doing.whole !== null && (
        <progress
          className="h-1 w-full"
          aria-label={t("update.progressLabel")}
          value={doing.soFar}
          max={doing.whole}
        />
      )}

      {doing.at === "ready" && (
        <Button
          type="button"
          size="xs"
          onClick={() => {
            restartIntoTheNewVersion().catch(() => {
              /* Nothing returns from a restart that worked, so this is one that did not. The
                 version on disk is already the new one; opening it again by hand runs it. */
            });
          }}
        >
          {t("update.restart")}
        </Button>
      )}

      {doing.at === "failed" && (
        <div className="flex gap-1.5">
          <Button
            type="button"
            size="xs"
            onClick={() => install(doing.offered)}
          >
            {t("update.retry")}
          </Button>
          <Button
            type="button"
            size="xs"
            variant="ghost"
            onClick={() => setDoing({ at: "hidden", offered: doing.offered })}
          >
            {t("update.dismiss")}
          </Button>
        </div>
      )}
    </div>
  );
}

/**
 * What the strip says while it is doing something, or nothing while it is not: in its own words
 * when the sidebar is open, and in the hint of its mark when it is folded.
 */
function said(
  doing: Doing,
  size: (bytes: number) => string,
  t: Translator,
): string | null {
  switch (doing.at) {
    case "nothing":
    case "hidden":
      return null;
    case "offered":
      return t("update.offered", {
        version: doing.offered.version,
        size: size(doing.offered.bytes),
      });
    case "coming":
      return doing.whole === null
        ? t("update.arrived", { done: size(doing.soFar) })
        : t("update.coming", {
            done: size(doing.soFar),
            total: size(doing.whole),
          });
    case "putting":
      return t("update.putting");
    case "ready":
      return t("update.ready");
    case "failed":
      return t(doing.why);
  }
}

/** What the strip is doing about a newer version, as the About panel reads it. */
function offerOf(doing: Doing): StripOffer {
  switch (doing.at) {
    case "nothing":
    case "hidden":
      return null;
    case "offered":
      return { at: "offering", version: doing.offered.version };
    // A failed install is the strip's to explain, whatever went wrong: "install it from the sidebar"
    // beside "this copy cannot be replaced" would send somebody to a door that is shut.
    case "failed":
    case "coming":
    case "putting":
    case "ready":
      return { at: "installing", version: doing.offered.version };
  }
}

/**
 * Which sentence a failure gets.
 *
 * Two of them are worth telling apart and the rest are not. A download that did not arrive is a bad
 * afternoon; one carrying somebody else's signature is not, and a person deserves to be told which
 * of those happened rather than *something went wrong* over both.
 */
function whyOf(reason: unknown): TranslationKey {
  const code = codeOf(reason);

  // The download was somebody else's, or was not the version offered.
  if (code === "providerProtocol") return "update.notOurs";
  // The copy is one this cannot replace: somewhere it may not write, or a system that would not
  // install it. About the copy rather than the download, so neither sentence about a download fits.
  if (code === "notOursToReplace") return "update.notOursToReplace";
  if (code === "storageUnavailable") return "update.nowhereToPutIt";

  return "update.failed";
}

/** The code a failure came with, or nothing where it came with none. */
function codeOf(reason: unknown): string {
  return typeof reason === "object" && reason !== null && "code" in reason
    ? String((reason as { code: unknown }).code)
    : "";
}
