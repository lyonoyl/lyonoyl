/**
 * When the mail was last current, said the way a person would say it.
 *
 * Rounded on purpose: nobody needs "updated 4 minutes and 12 seconds ago", and a line that changes
 * every second is a line that draws the eye for nothing. Its own file because two places say it and
 * must say it alike: the line at the foot, and the panel that line opens.
 */
export function howLongAgo(at: number, language: string): string {
  const seconds = Math.max(0, Math.round(Date.now() / 1000 - at));
  const relative = new Intl.RelativeTimeFormat(language, { numeric: "auto" });

  if (seconds < 60) return relative.format(-seconds, "second");
  if (seconds < 3600)
    return relative.format(-Math.round(seconds / 60), "minute");
  if (seconds < 86_400)
    return relative.format(-Math.round(seconds / 3600), "hour");

  return relative.format(-Math.round(seconds / 86_400), "day");
}
