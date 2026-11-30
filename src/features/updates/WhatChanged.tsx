import { X } from "lucide-react";

import { useI18n } from "@/shared/i18n";
import type { WhatChangedDto } from "@/shared/ipc/generated/WhatChangedDto";
import { PointerHint } from "@/shared/ui/PointerHint";
import { Button } from "@/shared/ui/primitives/button";

/**
 * What changed in the version now running, from the first start after it was installed until it is
 * closed.
 *
 * **Where a message is read, while none is.** It takes the reading pane in place of the line asking
 * for a message, with the list beside it as ever, and gives the pane to any message opened there.
 * Its own cross closes it, and that is what marks it read: marking it read as it appears would lose
 * it for somebody who was interrupted before reading a word.
 *
 * **In the language the person chose.** The release writes a note for every catalogue the window
 * has, and the one shown is the one for the language in use; English, the language every catalogue
 * is kept level with, where a release wrote nothing in it.
 *
 * **The text is what the release wrote, and it is shown as text.** Not as markup, not as anything a
 * browser interprets: what a message may not do to this window, a release note may not do either,
 * and the day this project's own release process is the thing that was tampered with is exactly the
 * day that matters.
 */
export function WhatChanged({
  changed,
  onClose,
}: {
  changed: WhatChangedDto;
  /** Closes it for good, which is what marks it read. */
  onClose: () => void;
}) {
  const { t, language } = useI18n();
  // The release names a note after its catalogue file, `pt-BR`; the window names a language in
  // lower case, `pt-br`. A tag is the same tag in either case.
  const own = Object.entries(changed.notes).find(
    ([tag]) => tag.toLowerCase() === language,
  )?.[1];
  // The first that says something: a note left blank in this language is no note in it.
  const notes =
    [own, changed.notes.en].find(
      (note) => note !== undefined && note.trim() !== "",
    ) ?? "";
  const closeLabel = t("update.changesClose");

  return (
    <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto p-6">
      {/* The cross in the heading's line rather than laid over it, so neither covers the other
          whatever the length of either. */}
      <div className="flex items-start gap-3">
        <h2 className="min-w-0 flex-1 text-lg font-semibold [overflow-wrap:anywhere]">
          {t("update.changesTitle", { version: changed.version })}
        </h2>
        <PointerHint label={closeLabel} side="bottom">
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            aria-label={closeLabel}
            onClick={onClose}
          >
            <X />
          </Button>
        </PointerHint>
      </div>

      {notes.trim() === "" ? (
        <p className="text-sm text-muted-foreground">
          {t("update.changesEmpty")}
        </p>
      ) : (
        // `whitespace-pre-wrap` because the release wrote lines and they are lines. Anything that
        // turned them into markup would be this window interpreting text that arrived over a
        // network.
        <p className="max-w-prose whitespace-pre-wrap text-sm leading-relaxed">
          {notes}
        </p>
      )}
    </div>
  );
}
