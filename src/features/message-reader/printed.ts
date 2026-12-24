import { writerOf } from "@/entities/message";
import type { Translator } from "@/shared/i18n";
import type { MessageDetailsDto } from "@/shared/ipc/generated/MessageDetailsDto";
import type { PrintHeadingDto } from "@/shared/ipc/generated/PrintHeadingDto";
import type { PrintRowDto } from "@/shared/ipc/generated/PrintRowDto";
import type { RecipientsDto } from "@/shared/ipc/generated/RecipientsDto";

/**
 * Text set apart from what is around it, as the reader sets each name and address apart with
 * `<bdi>`: a name written right to left, or one carrying a character that turns text around, cannot
 * reorder the address beside it on paper either.
 */
function apart(text: string): string {
  return `\u2068${text}\u2069`;
}

/** Who a message is from, as the reader writes it: the name, then the address in angle brackets. */
function from(message: MessageDetailsDto): string | null {
  const { name, address } = writerOf(message);

  if (address === null) return name === null ? null : apart(name);
  return name === null ? apart(address) : `${apart(name)} <${apart(address)}>`;
}

/**
 * The people one header names, joined the way the language joins a list, and how many more there
 * are where the core did not hand them all over. On paper there is no button to show the rest, so
 * every one handed over is written.
 */
function among(
  recipients: RecipientsDto,
  t: Translator,
  language: string,
): string {
  const more = recipients.all - recipients.shown.length;
  const counted =
    more > 0 ? [t("printing.moreRecipients", { count: more })] : [];

  return new Intl.ListFormat(language).format([
    ...recipients.shown.map(apart),
    ...counted,
  ]);
}

/**
 * The lines printed above a message: its subject, then who it is from, who it is for and who is
 * kept informed, and when it came, in the words and the language of the window.
 */
export function printedHeading(
  message: MessageDetailsDto,
  {
    t,
    language,
    dir,
    dates,
  }: {
    t: Translator;
    language: string;
    dir: "ltr" | "rtl";
    dates: Intl.DateTimeFormat;
  },
): PrintHeadingDto {
  const rows: PrintRowDto[] = [];
  const sender = from(message);

  if (sender !== null) rows.push({ label: t("printing.from"), value: sender });
  if (message.to.shown.length > 0) {
    rows.push({ label: t("printing.to"), value: among(message.to, t, language) });
  }
  if (message.cc.shown.length > 0) {
    rows.push({ label: t("printing.copy"), value: among(message.cc, t, language) });
  }
  rows.push({
    label: t("printing.date"),
    value: dates.format(new Date(message.receivedAt * 1000)),
  });

  return {
    title: message.subject ?? t("printing.noSubject"),
    rows,
    rightToLeft: dir === "rtl",
    language,
  };
}
