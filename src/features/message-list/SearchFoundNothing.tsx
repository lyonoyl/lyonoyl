import type { Translator } from "@/shared/i18n";

/**
 * What a search that found nothing says where its rows would be.
 *
 * Said of unread mail alone while that is all the list shows: read messages may match and be
 * hidden, and "nothing matches" would not be true of them. The note under it is said here rather
 * than nowhere: mail whose text is not on this device cannot be searched by its text, and a person
 * looking at an empty list deserves to know which of the two happened.
 */
export function SearchFoundNothing({
  unreadOnly,
  t,
}: {
  /** Whether the list shows only unread mail. */
  unreadOnly: boolean;
  t: Translator;
}) {
  return (
    <div className="space-y-1 text-center">
      <p>{t(unreadOnly ? "search.nothingUnread" : "search.nothing")}</p>
      <p className="text-xs text-muted-foreground">
        {t("search.onlyWhatIsHere")}
      </p>
    </div>
  );
}
