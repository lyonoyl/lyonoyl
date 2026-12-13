import {
  type ReactNode,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";

import { useI18n } from "@/shared/i18n";
import type { TranslationKey } from "@/shared/i18n/catalog";
import {
  aboutThisCopy,
  getPreferences,
  openTheProjectPage,
} from "@/shared/ipc/client";
import type { AboutDto } from "@/shared/ipc/generated/AboutDto";
import type { AppIconDto } from "@/shared/ipc/generated/AppIconDto";
import type { ProjectPageDto } from "@/shared/ipc/generated/ProjectPageDto";
import { appIconPicture } from "@/shared/ui/AppIcons";
import { Button } from "@/shared/ui/primitives/button";
import { useCovering } from "@/shared/ui/useCovering";

/**
 * The project's pages, in two lines: what it offers a person, then the terms it is offered under.
 */
const PAGES: ReadonlyArray<
  ReadonlyArray<{ page: ProjectPageDto; words: TranslationKey }>
> = [
  [
    { page: "releaseNotes", words: "about.releaseNotes" },
    { page: "source", words: "about.source" },
    { page: "donate", words: "about.donate" },
  ],
  [
    { page: "licenses", words: "about.licenses" },
    { page: "terms", words: "about.terms" },
    { page: "privacy", words: "about.privacy" },
  ],
];

/**
 * What the application is: the picture it wears, its name, the version running and the license it
 * is offered under, whether a newer version is out, what it is for, and the project's pages.
 *
 * Opened from the application menu on macOS and from the settings everywhere, by the shell
 * (`src/app/AboutWhenAsked.tsx`), which also hands it `check`: the look for a newer version belongs
 * to the updates, and this panel only says where it stands. A panel over the window like the others
 * (`useCovering.ts`), with nothing to fill in: the focus starts on Close, so Enter or Escape leaves at
 * once. A page opens in the system's browser, and the panel stays, so a second page is one more
 * press; a page that will not open leaves nothing to say here, since no press of this window can make
 * the system's browser open one.
 *
 * Nothing it shows is read from anywhere but this copy until somebody presses: the check for a
 * newer version waits for a press, like everything else that leaves this machine.
 */
export function About({
  check,
  onClose,
}: {
  check: ReactNode;
  onClose: () => void;
}) {
  const { t } = useI18n();
  const heading = useId();
  const close = useRef<HTMLButtonElement>(null);
  const root = useCovering(() => close.current?.focus({ preventScroll: true }));

  const [copy, setCopy] = useState<AboutDto | "asking" | "refused">("asking");
  /** The picture the application wears, as chosen in the settings, once read. */
  const [icon, setIcon] = useState<AppIconDto | null>(null);
  /**
   * Whether the settings say the welcome is finished. Until then it covers the whole window, the
   * sidebar an update is installed from included, so no check is offered that would send somebody
   * there.
   */
  const [welcomed, setWelcomed] = useState(false);
  useEffect(() => {
    let stillHere = true;
    aboutThisCopy()
      .then((said) => stillHere && setCopy(said))
      .catch(() => {
        /* No version is a line not drawn, which is better than one that is wrong. */
        if (stillHere) setCopy("refused");
      });
    getPreferences()
      .then((stored) => {
        if (!stillHere) return;
        setIcon(stored.appIcon);
        setWelcomed(stored.welcomed);
      })
      .catch(() => {
        /* The picture it is built with, which it wears until somebody picks another. */
        if (stillHere) setIcon("ember");
      });
    return () => {
      stillHere = false;
    };
  }, []);

  return createPortal(
    <div
      ref={root}
      tabIndex={-1}
      className="fixed inset-0 z-50 flex items-center justify-center bg-background/80 p-6 outline-none"
      onKeyDown={(event) => {
        // Keys stay in the panel: a letter or an arrow that reached the window would act on mail
        // under it.
        event.stopPropagation();
        if (event.key !== "Escape") return;
        event.preventDefault();
        onClose();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby={heading}
        className="flex max-h-full w-full max-w-md flex-col items-center gap-5 overflow-y-auto rounded-lg border border-border bg-background p-6 text-center shadow-lg"
      >
        {/* Its place held until the picture is known, so nothing below moves when it arrives. */}
        {icon === null ? (
          <div aria-hidden="true" className="size-20 shrink-0" />
        ) : (
          <img
            src={appIconPicture(icon)}
            alt=""
            width={80}
            height={80}
            className="size-20 shrink-0"
          />
        )}
        <div className="flex flex-col gap-1">
          <h1 id={heading} className="text-xl font-semibold tracking-tight">
            {t("about.name")}
          </h1>
          {typeof copy === "object" && (
            <p className="text-sm text-muted-foreground">
              {t("about.version", { version: copy.version })}
            </p>
          )}
        </div>

        {typeof copy === "object" && copy.updatesItself && welcomed && check}

        <p className="text-sm">{t("about.description")}</p>

        <div className="flex flex-col items-center gap-1">
          {PAGES.map((line, at) => (
            <div
              key={at}
              className="flex flex-wrap justify-center gap-x-4 gap-y-1"
            >
              {line.map(({ page, words }) => (
                <Button
                  key={page}
                  type="button"
                  variant="link"
                  size="xs"
                  className="h-auto px-0 text-sm font-normal"
                  onClick={() => {
                    void openTheProjectPage(page).catch(() => {});
                  }}
                >
                  {/* Medium under the pointer and the keyboard's focus, regular otherwise. The
                      medium word lies unseen under the regular one and holds its width, so the line
                      does not move when the weight changes. The underline is the visible word's:
                      a line drawn by the button would not reach inside the grid. */}
                  <span className="inline-grid">
                    <span
                      aria-hidden="true"
                      className="invisible col-start-1 row-start-1 font-medium"
                    >
                      {t(words)}
                    </span>
                    <span className="col-start-1 row-start-1 underline underline-offset-4 group-hover/button:font-medium group-focus-visible/button:font-medium">
                      {t(words)}
                    </span>
                  </span>
                </Button>
              ))}
            </div>
          ))}
        </div>

        <Button
          ref={close}
          type="button"
          variant="outline"
          className="self-stretch"
          onClick={onClose}
        >
          {t("about.close")}
        </Button>
      </div>
    </div>,
    document.body,
  );
}
