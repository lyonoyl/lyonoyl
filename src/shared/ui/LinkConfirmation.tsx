import { useEffect, useRef, useState } from "react";

import { useI18n } from "@/shared/i18n";
import { openLink } from "@/shared/ipc/client";
import type { LinkAsked } from "@/shared/ipc/generated/LinkAsked";
import { CopyLink } from "@/shared/ui/CopyLink";
import { Button } from "@/shared/ui/primitives/button";

/** A link somebody followed, waiting for an answer. */
export type Asked = {
  link: LinkAsked;
  /** Whether opening it has already failed once. */
  failed: boolean;
  /** Whether it is asked about only because the settings say to ask about every link. */
  canBeTurnedOff: boolean;
};

/**
 * The question asked before anything leaves this machine.
 *
 * Both forms of the host are shown when they differ: a name that reads as one thing and is written
 * as another is the whole of a homograph attack, and showing only the readable half is how it
 * works. The address comes here only to be shown, and copied as it is shown: what goes back is the
 * name it is known by.
 */
export function LinkConfirmation({
  asked,
  onCancel,
  onFailed,
}: {
  asked: Asked;
  onCancel: () => void;
  onFailed: () => void;
}) {
  const { t } = useI18n();
  const { link } = asked;
  const refuse = useRef<HTMLButtonElement>(null);
  /** Whether the clipboard refused the address the last time it was asked to take it. */
  const [notCopied, setNotCopied] = useState(false);

  // Focus goes to the refusal, not to the opening. This panel appears because somebody clicked a
  // link inside a message, and a message is hostile input: a stray Enter must decline. Without
  // this, focus stayed wherever it was and the panel was a wall that keyboard could not answer.
  // The panel stays at its top all the same: where the link leads is read before the answer.
  useEffect(() => {
    refuse.current?.focus({ preventScroll: true });
  }, []);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-background/80 p-6"
      // Escape declines, the same key on all three systems.
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        event.stopPropagation();
        onCancel();
      }}
    >
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="link-title"
        // A name runs to 253 characters, and its end is what says whose site it is: it is broken
        // wherever it must be, so that all of it is seen. What is taller than the window then
        // scrolls inside the panel.
        className="flex max-h-full w-full max-w-lg flex-col gap-4 overflow-y-auto rounded-lg border border-border bg-background p-6 [overflow-wrap:anywhere] shadow-lg"
      >
        <h1 id="link-title" className="text-lg font-semibold tracking-tight">
          {t("link.title")}
        </h1>
        {/* An address reads left to right in every language. Laid out right to left, the box
            opens on the end of a long one and its punctuation moves to the other side -- in the
            dialog a person reads to judge where a link from somebody else's mail leads. */}
        {link.host && (
          <p
            dir="ltr"
            className="text-xl font-semibold tracking-tight [text-align:match-parent]"
          >
            {link.host}
          </p>
        )}
        {/* Named as the link itself writes it: a name that only looks like the one the words say
            would read as the same name twice. */}
        {link.says && (
          <p className="text-sm font-medium">
            {t("link.says", {
              shown: link.says,
              host: link.hostAsWritten ?? link.host,
            })}
          </p>
        )}
        {link.hostAsWritten && (
          <p className="text-sm text-muted-foreground">
            {t("link.writtenAs", { written: link.hostAsWritten })}
          </p>
        )}
        {/* The button that copies it at its end, inside the box: what it copies is what the box
            shows, whole, however much of it fits. An address can run to thousands of characters,
            and a box as tall as one would push the answer below the window: past eight lines the
            address scrolls inside it instead. */}
        <div
          dir="ltr"
          className="flex items-center rounded-md border border-border bg-muted"
        >
          <p className="max-h-36 min-w-0 flex-1 overflow-auto px-3 py-2 font-mono text-xs">
            {link.url}
          </p>
          <CopyLink
            address={link.url}
            onCopied={(copied) => setNotCopied(!copied)}
          />
        </div>
        {notCopied && (
          <p role="alert" className="text-sm text-destructive">
            {t("link.copyFailed")}
          </p>
        )}
        {link.tagsRemoved > 0 && (
          <p className="text-sm text-muted-foreground">
            {t("link.tagsRemoved", { count: link.tagsRemoved })}
          </p>
        )}
        <p className="text-sm text-muted-foreground">{t("link.body")}</p>
        {asked.canBeTurnedOff && (
          <p className="text-sm text-muted-foreground">
            {t("link.canBeTurnedOff")}
          </p>
        )}
        {asked.failed && (
          <p role="alert" className="text-sm text-destructive">
            {t("link.failed")}
          </p>
        )}
        <div className="flex gap-2">
          <Button
            onClick={() => {
              openLink(link.name).then(onCancel).catch(onFailed);
            }}
          >
            {t("link.open")}
          </Button>
          <Button ref={refuse} variant="ghost" onClick={onCancel}>
            {t("link.cancel")}
          </Button>
        </div>
      </div>
    </div>
  );
}
