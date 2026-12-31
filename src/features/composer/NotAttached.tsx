import { useI18n, type TranslationKey } from "@/shared/i18n";

/** Why something did not go with the message. */
export type Refusal = "folder" | "notRead" | "tooLarge" | "alias";

/** Something that did not go with the message, by the name it has on the disk. */
export type Refused = { name: string; why: Refusal };

/** What is said of one thing, which it names, and of several, whose names stand under it. */
const SAID: Record<Refusal, { one: TranslationKey; several: TranslationKey }> = {
  folder: {
    one: "compose.droppedFolder",
    several: "compose.droppedFolderSeveral",
  },
  notRead: {
    one: "compose.droppedNotRead",
    several: "compose.droppedNotReadSeveral",
  },
  tooLarge: { one: "compose.leftBehind", several: "compose.leftBehindSeveral" },
  alias: { one: "compose.droppedAlias", several: "compose.droppedAliasSeveral" },
};

/** How many names stand under a sentence before the rest are only counted. */
const FIRST = 5;

/**
 * What did not go with the message, and why: a sentence for each reason, however many it holds
 * for. A sentence for each file would push the message off the screen of somebody who dropped
 * three hundred photographs on it.
 */
export function NotAttached({ refused }: { refused: Refused[] }) {
  const { t, language } = useI18n();
  const reasons = [...new Set(refused.map((one) => one.why))];
  if (reasons.length === 0) return null;

  return (
    <div
      role="alert"
      className="flex flex-col gap-1 text-sm [overflow-wrap:anywhere] text-destructive"
    >
      {reasons.map((why) => {
        const names = refused
          .filter((one) => one.why === why)
          .map((one) => one.name);
        if (names.length === 1)
          return <p key={why}>{t(SAID[why].one, { name: names[0] })}</p>;

        // One more than are shown is shown as well: counting it would take the room its name does.
        const shown = names.length > FIRST + 1 ? names.slice(0, FIRST) : names;
        const more = names.length - shown.length;
        // Each in quotation marks: a name may hold a comma, or the word that joins the list.
        const listed = shown.map((name) =>
          t("compose.notAttachedName", { name }),
        );
        if (more > 0) listed.push(t("compose.notAttachedMore", { count: more }));
        // Thai writes the word joining a list right against what comes after it, but a quotation
        // mark stands apart from any word. Of its two lists, that of measures keeps the space.
        const type = language === "th" && more === 0 ? "unit" : "conjunction";
        return (
          <div key={why}>
            <p>{t(SAID[why].several, { count: names.length })}</p>
            <p>
              {new Intl.ListFormat(language, { type })
                .formatToParts(listed)
                .map((part, at) =>
                  part.type === "element" ? (
                    // Set apart, so names in Arabic side by side keep their order in English.
                    <span key={at} className="[unicode-bidi:isolate]">
                      {part.value}
                    </span>
                  ) : (
                    part.value
                  ),
                )}
            </p>
          </div>
        );
      })}
    </div>
  );
}
