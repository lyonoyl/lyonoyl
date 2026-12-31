import { useEffect, useRef } from "react";

import { useTranslation } from "@/shared/i18n";
import { Button } from "@/shared/ui/primitives/button";

/**
 * What becomes of a message somebody is leaving: kept among the drafts, thrown away, or written on.
 *
 * Instead of the form rather than over it: what is being decided is what happens to everything in
 * the form, and a question a person has to read past the thing it is about is a question answered
 * by whichever button is nearer.
 */
export function KeepDraft({
  onKeep,
  onDiscard,
  onCancel,
}: {
  onKeep: () => void;
  onDiscard: () => void;
  onCancel: () => void;
}) {
  const t = useTranslation();
  const question = useRef<HTMLDivElement>(null);

  // The form is gone from under the pointer, so the focus has to be put somewhere. Left alone it
  // fell to the document: the question was announced by nothing and Tab started again at the top
  // of the window.
  useEffect(() => question.current?.focus(), []);

  return (
    <div
      ref={question}
      tabIndex={-1}
      role="alertdialog"
      aria-labelledby="keep-draft-asks"
      className="m-auto flex max-w-md flex-col items-start gap-3 p-8 outline-none"
    >
      <h1 id="keep-draft-asks" className="text-lg font-semibold tracking-tight">
        {t("compose.keepDraft")}
      </h1>
      <p className="text-sm text-muted-foreground">
        {t("compose.keepDraftBody")}
      </p>
      <div className="mt-2 flex items-center gap-2">
        <Button type="button" onClick={onKeep}>
          {t("compose.keepIt")}
        </Button>
        <Button type="button" variant="danger" onClick={onDiscard}>
          {t("compose.discardIt")}
        </Button>
        <Button type="button" variant="ghost" onClick={onCancel}>
          {t("compose.cancel")}
        </Button>
      </div>
    </div>
  );
}
