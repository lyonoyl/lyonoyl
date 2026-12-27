import { useI18n } from "@/shared/i18n";

/// How many messages a conversation holds, shown only when there is more than one.
///
/// A "1" beside every subject would be noise on every row and information on none. The number is
/// read out for a screen reader, because "3" beside a subject means nothing said aloud.
export function ConversationSize({
  of,
  open,
  onToggle,
}: {
  of: number;
  open: boolean;
  onToggle: () => void;
}) {
  const { t } = useI18n();

  if (of < 2) return null;

  return (
    <button
      type="button"
      // Out of the tab order, not out of reach: the list draws the visible band plus twelve rows
      // either side, so leaving these in it put twenty to forty stops between the list and
      // whatever comes after it — and each one scrolled the list as it took focus, so the wall
      // regrew as somebody walked it. The keyboard opens a conversation with the arrows instead.
      tabIndex={-1}
      aria-expanded={open}
      aria-label={t("list.inConversation", { count: of })}
      // The row underneath opens a message; this opens the conversation. The click must not do both.
      onClick={(event) => {
        event.stopPropagation();
        onToggle();
      }}
      // Taller than the subject beside it, and drawn over the gaps above and below rather than
      // making the line taller: a row's height is fixed, and a taller line takes its height off the
      // foot of the preview, through the letters of its last line.
      className={`-my-0.5 shrink-0 rounded-full px-1.5 text-[0.625rem] leading-[1.125rem] tabular-nums transition-colors ${
        open
          ? "bg-primary text-primary-foreground"
          : "bg-muted text-muted-foreground hover:bg-muted-foreground/20"
      }`}
    >
      {of}
    </button>
  );
}
