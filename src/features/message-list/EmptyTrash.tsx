import { useEffect, useState } from "react";

import { emptyFolder, emptyingTakes } from "@/shared/ipc/client";
import type { Translator } from "@/shared/i18n";
import type { ChosenDto } from "@/shared/ipc/generated/ChosenDto";
import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";
import { Button } from "@/shared/ui/primitives/button";

/**
 * A button whose label wraps inside it before the panel grows wider than the list: the column can
 * be dragged narrower than a long word, and a label that will not wrap runs out of its button. A
 * word is broken only where it is longer than the button. Hyphenation stays off: it cuts a word at
 * any line end, not only one longer than its box, so whole words split where every one fits.
 */
const WRAPS =
  "h-auto min-h-8 max-w-full py-1 text-center whitespace-normal [overflow-wrap:anywhere]";

/**
 * The way to be rid of everything the trash holds, offered where the trash is open.
 *
 * Floating over the list rather than sitting under it, so opening the trash does not shove its
 * rows up by the height of an offer -- and so it is in the same corner as the notice about a
 * message just filed, which is the other thing the list has to say about itself.
 *
 * It asks first, and says how many. There is no way back from this: what is queued is one
 * permanent deletion per message, and the trash is exactly the place where the way back used to
 * be. A single press that emptied it would be a person one slip away from mail nobody can return.
 *
 * How many is what emptying takes, as the core counts it, and not what the list holds: a message
 * already on its way out keeps its row until its server answers, and the list under a filter of
 * unread mail shows only part of the trash. The offer stands while emptying would take anything.
 */
export function EmptyTrash({
  folderId,
  generation,
  onEmptied,
  t,
}: {
  folderId: FolderIdDto;
  /**
   * Which time the list has read itself, which it does again when mail changes and once the trash
   * is emptied: the trash is counted again then.
   */
  generation: number;
  /** Told what was thrown away once the instructions are queued: the list takes it out at once. */
  onEmptied: (emptied: ChosenDto[]) => void;
  t: Translator;
}) {
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);

  /** What emptying takes, for the trash it was counted for. */
  const [takes, setTakes] = useState<{ of: FolderIdDto; count: number } | null>(null);
  useEffect(() => {
    let current = true;
    emptyingTakes(folderId)
      .then((count) => {
        if (current) setTakes({ of: folderId, count });
      })
      .catch(() => {
        /* Not counted, the count before stands, or nothing is offered: nothing to say how many. */
      });
    return () => {
      current = false;
    };
  }, [folderId, generation]);

  const count = takes?.of === folderId ? takes.count : null;

  if (count === null || count === 0) return null;

  const empty = () => {
    if (busy) return;
    setBusy(true);

    emptyFolder(folderId)
      .then((emptied) => {
        setAsking(false);
        onEmptied(emptied);
      })
      .catch(() => {
        // Nothing was queued and nothing changes on screen, which is the honest answer to "it did
        // not happen". The offer stays where it was, to be pressed again or left alone.
      })
      .finally(() => setBusy(false));
  };

  // The words and the buttons share a line where the words fit on it whole beside them, and the
  // buttons go under the words where they do not, at the end of the line. Kept on one line come
  // what may, a narrow list squeezes the question into a column of single words with the buttons
  // drawn over it.
  return (
    <div className="pointer-events-auto absolute inset-x-3 bottom-3 z-10 flex flex-wrap items-center gap-x-3 gap-y-2 rounded-lg border border-border bg-popover/95 px-3 py-2 text-sm shadow-lg backdrop-blur">
      <span className="min-w-0 flex-auto break-words text-muted-foreground">
        {asking
          ? t("trash.emptyAsks", { count })
          : t("trash.holds", { count })}
      </span>

      <div className="ms-auto flex max-w-full min-w-0 flex-wrap justify-end gap-2">
        {asking ? (
          <>
            <Button
              type="button"
              variant="destructive"
              size="sm"
              className={WRAPS}
              disabled={busy}
              onClick={empty}
            >
              {t("trash.emptyForGood")}
            </Button>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className={WRAPS}
              disabled={busy}
              onClick={() => setAsking(false)}
            >
              {t("trash.keepThem")}
            </Button>
          </>
        ) : (
          <Button
            type="button"
            variant="outline"
            size="sm"
            className={WRAPS}
            onClick={() => setAsking(true)}
          >
            {t("trash.empty")}
          </Button>
        )}
      </div>
    </div>
  );
}
