import { systemHere, type System } from "@/shared/platform";

/**
 * Whether a key belongs to whoever is typing rather than to the window.
 *
 * A one-letter shortcut in a mail client is a trap without this: `c` typed into a subject line
 * would throw away the message being written and open another. So the window's keys are inert
 * wherever text is being entered, and that includes the composer's own body, which is a
 * contenteditable rather than a field.
 */
export function somebodyIsTyping(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;

  if (target.isContentEditable) return true;

  const tag = target.tagName;
  if (tag === "TEXTAREA" || tag === "SELECT") return true;

  // A button and a checkbox are inputs too, and neither takes text. Only the ones that do.
  if (tag !== "INPUT") return false;

  const kind = (target as HTMLInputElement).type;
  return !["button", "checkbox", "radio", "range", "reset", "submit"].includes(
    kind,
  );
}

/**
 * Whether a click adds its row to what is selected, or takes it out: with Cmd on macOS and with
 * Ctrl on Windows and Linux, the way a list is chosen from on each of them. On macOS a click with
 * Ctrl is the other button's, which opens the row's menu, so there it adds nothing.
 */
export function addsToTheChoice(
  click: { metaKey: boolean; ctrlKey: boolean; altKey: boolean },
  system: System = systemHere(),
): boolean {
  if (click.altKey) return false;

  return system === "mac"
    ? click.metaKey && !click.ctrlKey
    : click.ctrlKey && !click.metaKey;
}

/**
 * Whether this keystroke is a plain letter rather than a system-wide command.
 *
 * `Cmd+C` and `Ctrl+C` copy, on every one of the three systems, and a window that read them as
 * "write a message" would take the clipboard away from everybody who uses it.
 */
export function isPlainKey(event: {
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
}): boolean {
  return !event.metaKey && !event.ctrlKey && !event.altKey;
}

/** What a chord asks for: each but the flag and the junk is also asked for by a letter. */
export type MailChord =
  | "compose"
  | "answer"
  | "answerAll"
  | "forward"
  | "throwAway"
  | "flag"
  | "junk";

/**
 * What a key asked of the message being read, or of the several selected: a new one for each
 * press, so whoever answers it answers each press once.
 */
export type Asked = { what: Exclude<MailChord, "compose"> };

/**
 * What this keystroke asks for, where it is one of the chords mail applications answer to: `Cmd`
 * on macOS and `Ctrl` on Windows and Linux, with `N` for a new message, `R` to answer, `Shift` and
 * `R` to answer everybody, `Shift` and `F` to pass a message on, `Shift` and `L` to flag it or take
 * its flag off, `Shift` and `J` to move it to junk or out of it, and Delete or Backspace to throw
 * it away. `null` for anything else.
 *
 * `code` rather than `key`, for the reason `opensSettings` gives.
 */
export function mailChord(event: {
  code: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}): MailChord | null {
  if (!(event.metaKey || event.ctrlKey) || event.altKey) return null;

  switch (event.code) {
    case "KeyN":
      return event.shiftKey ? null : "compose";
    case "KeyR":
      return event.shiftKey ? "answerAll" : "answer";
    case "KeyF":
      return event.shiftKey ? "forward" : null;
    case "KeyL":
      return event.shiftKey ? "flag" : null;
    case "KeyJ":
      return event.shiftKey ? "junk" : null;
    case "Backspace":
    case "Delete":
      return event.shiftKey ? null : "throwAway";
    default:
      return null;
  }
}

/**
 * Whether this keystroke asks for the last message put away back: `Cmd+Z` on macOS and `Ctrl+Z` on
 * Windows and Linux, the key every application on each of them undoes with. Not with Shift, which
 * goes the other way, and not with Option or Alt.
 *
 * The letter the layout writes on the key, where it writes Latin letters, and the key's place only
 * where it writes another script. Z changes places with Y on a German keyboard and with W on a
 * French one, and the system undoes with whichever key says Z there: read by its place, the key
 * would be the one a French keyboard closes the window with. A Russian keyboard has no Z, and the
 * system reads its keys by the places they have on an American one, as `opensSettings` does.
 */
export function takesBack(event: {
  key: string;
  code: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}): boolean {
  if (!(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey) {
    return false;
  }

  return /^[a-z]$/i.test(event.key)
    ? event.key.toLowerCase() === "z"
    : event.code === "KeyZ";
}

/**
 * Whether this keystroke asks for the message being read on paper: `Cmd+P` on macOS and `Ctrl+P` on
 * Windows and Linux, the key every application on each of them prints with. Not with Shift, Option
 * or Alt. Read by the letter where the layout writes Latin letters and by the key's place where it
 * does not, as `takesBack` reads Z.
 */
export function printsTheMessage(event: {
  key: string;
  code: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}): boolean {
  if (!(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey) {
    return false;
  }

  return /^[a-z]$/i.test(event.key)
    ? event.key.toLowerCase() === "p"
    : event.code === "KeyP";
}

/**
 * Whether this keystroke selects everything there is: `Cmd+A` on macOS and `Ctrl+A` on Windows and
 * Linux, read by the letter where the layout writes Latin letters and by the key's place where it
 * does not, as `takesBack` reads Z.
 */
export function selectsEverything(event: {
  key: string;
  code: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}): boolean {
  if (!(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey) {
    return false;
  }

  return /^[a-z]$/i.test(event.key)
    ? event.key.toLowerCase() === "a"
    : event.code === "KeyA";
}

/**
 * Whether this keystroke is the one that opens the settings.
 *
 * `Cmd+,` on macOS and `Ctrl+,` on Windows and Linux — the same place in every application on
 * each of them, which is the whole reason it is the one shortcut here that is not a plain letter.
 *
 * `code` rather than `key`, because `key` is whatever the layout puts on that key: on a Russian
 * layout it is a Cyrillic letter, and a person whose keyboard is in Russian reaches for the same
 * physical key and expects the same thing to happen.
 */
export function opensSettings(event: {
  code: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}): boolean {
  return (
    event.code === "Comma" &&
    (event.metaKey || event.ctrlKey) &&
    !event.altKey &&
    !event.shiftKey
  );
}
