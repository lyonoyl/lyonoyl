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
 * Whether a key was pressed in an open menu, which keeps every one of them: a letter goes to the
 * entry it begins, and Escape closes the menu and nothing behind it. Handed on, the `c` that finds
 * a folder called "Clients" would also open a message.
 */
export function pressedInAMenu(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement && target.closest('[role="menu"]') !== null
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

/** What a key asks of the window's mail: by a chord, by a letter alone, or by either. */
export type MailKey =
  | "compose"
  | "answer"
  | "answerAll"
  | "forward"
  | "throwAway"
  | "flag"
  | "junk"
  | "archive"
  | "moveTo"
  | "nextUnread"
  | "previousUnread";

/**
 * What a key asked of the message being read, of the several selected or of the list: a new one
 * for each press, so whoever answers it answers each press once.
 */
export type Asked = { what: Exclude<MailKey, "compose"> };

/** A key as it was pressed, with what was held down with it. */
interface Pressed {
  key: string;
  code: string;
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
}

/**
 * What a key of another script says of itself: a letter of that script, a mark written over one, or
 * nothing of its own, as one that waits for the next key or that an input method has taken.
 */
const ANOTHER_SCRIPT =
  /^(?:Dead|Process|Unidentified)$|^(?!\p{Script=Latin})[\p{L}\p{M}]/u;

/**
 * The letter a key stands for, in lower case, or nothing for a key that stands for none.
 *
 * The letter the layout writes on the key, and the key's place only where it writes another script
 * there. Z changes places with Y on a German keyboard and with W on a French one, and M stands
 * beside L on the French one: the system goes by whichever key says the letter there, and read by
 * its place, Undo would be the key a French keyboard closes the window with. A Russian keyboard has
 * no Z, and the system reads its keys by the places they have on an American one, as
 * `opensSettings` does.
 *
 * A key that writes a sign, or a Latin letter with a mark, is that and not the letter an American
 * keyboard has in its place: with Shift a French one has the question mark in M's, and with Cmd it
 * asks macOS for help. Only a chord with Ctrl, as Windows and Linux hold them, goes by the place
 * whatever the key writes. While Cmd is held macOS writes Latin letters on every keyboard, but with
 * Ctrl a key says what it writes without it, and with Shift an Arabic keyboard has a slash in L's.
 */
function letterOf(event: Pressed): string | undefined {
  if (/^[a-z]$/i.test(event.key)) return event.key.toLowerCase();
  const withCtrl = event.ctrlKey && !event.metaKey;
  if (!withCtrl && !ANOTHER_SCRIPT.test(event.key)) return undefined;
  return /^Key([A-Z])$/.exec(event.code)?.[1].toLowerCase();
}

/**
 * Whether `Cmd` is held, as on macOS, or `Ctrl`, as on Windows and Linux. Not the two together,
 * which is another chord, nor either with Option or Alt.
 */
function holdsTheChordKey(event: Pressed): boolean {
  return event.metaKey !== event.ctrlKey && !event.altKey;
}

/** Whether this is one letter held with the chord key, and with nothing else. */
function isChordOf(letter: string, event: Pressed): boolean {
  return (
    holdsTheChordKey(event) && !event.shiftKey && letterOf(event) === letter
  );
}

/** What each letter asks for when it is typed alone. */
const LETTERS: ReadonlyMap<string, MailKey> = new Map([
  ["c", "compose"],
  ["r", "answer"],
  ["a", "answerAll"],
  ["f", "forward"],
  ["n", "nextUnread"],
  ["p", "previousUnread"],
]);

/**
 * What a letter typed alone asks for, or `null` for a key that asks for nothing. Caps Lock changes
 * nothing about it, and with Shift held it is another key.
 */
export function mailLetter(event: Pressed): MailKey | null {
  if (!isPlainKey(event) || event.shiftKey) return null;
  return LETTERS.get(letterOf(event) ?? "") ?? null;
}

/**
 * Whether this keystroke marks what is chosen in the list read or unread: U, in either case. Not
 * with Option or Alt, which change what a key writes.
 */
export function marksRead(event: Pressed): boolean {
  return !event.altKey && letterOf(event) === "u";
}

/**
 * What a sign typed alone opens: the slash goes to the search, and the question mark opens the list
 * of keys, in the shape the keyboard writes it, which is its own on an Arabic keyboard and on a
 * Chinese one. A Hindi keyboard writes a letter in the slash's place, and that key is the one.
 */
export function windowSign(event: Pressed): "search" | "keys" | null {
  if (!isPlainKey(event)) return null;
  if (/^[?؟？]$/.test(event.key)) return "keys";
  const inItsPlace =
    event.code === "Slash" && !event.shiftKey && ANOTHER_SCRIPT.test(event.key);
  return event.key === "/" || inItsPlace ? "search" : null;
}

/** What each letter asks for with the chord key held, and with Shift held beside it. */
const CHORDS: ReadonlyMap<string, MailKey> = new Map([
  ["n", "compose"],
  ["r", "answer"],
]);
const CHORDS_WITH_SHIFT: ReadonlyMap<string, MailKey> = new Map([
  ["r", "answerAll"],
  ["f", "forward"],
  ["l", "flag"],
  ["m", "moveTo"],
  ["j", "junk"],
]);

/**
 * What this keystroke asks for, where it is one of the chords mail applications answer to: `Cmd`
 * on macOS and `Ctrl` on Windows and Linux with a letter, or with Delete or Backspace to throw a
 * message away. `null` for anything else.
 *
 * Archiving is the one chord that differs by more than that key: `Ctrl` and `Cmd` with `A` on
 * macOS, which is its Mail's own, and `Ctrl` and `Shift` with `A` elsewhere. Neither answers on the
 * other's system, and `Cmd+A` or `Ctrl+A` goes on selecting everything.
 */
export function mailChord(
  event: Pressed,
  system: System = systemHere(),
): MailKey | null {
  if (letterOf(event) === "a") {
    const archives =
      event.ctrlKey &&
      !event.altKey &&
      (system === "mac"
        ? event.metaKey && !event.shiftKey
        : event.shiftKey && !event.metaKey);
    return archives ? "archive" : null;
  }
  if (!holdsTheChordKey(event)) return null;
  if (event.code === "Backspace" || event.code === "Delete")
    return event.shiftKey ? null : "throwAway";

  const chords = event.shiftKey ? CHORDS_WITH_SHIFT : CHORDS;
  return chords.get(letterOf(event) ?? "") ?? null;
}

/**
 * Whether this keystroke asks for the last message put away back: `Cmd+Z` on macOS and `Ctrl+Z` on
 * Windows and Linux, the key every application on each of them undoes with. Not with Shift, which
 * goes the other way.
 */
export function takesBack(event: Pressed): boolean {
  return isChordOf("z", event);
}

/**
 * Whether this keystroke asks for the message being read on paper: `Cmd+P` on macOS and `Ctrl+P` on
 * Windows and Linux, the key every application on each of them prints with.
 */
export function printsTheMessage(event: Pressed): boolean {
  return isChordOf("p", event);
}

/**
 * Whether a web view left to itself would print the page it holds at this keystroke, and that page
 * is the window: the key for printing, and the same with Shift, which on Windows goes straight to
 * the system's dialog.
 */
export function printsTheWindow(event: Pressed): boolean {
  return holdsTheChordKey(event) && letterOf(event) === "p";
}

/**
 * Whether this keystroke selects everything there is: `Cmd+A` on macOS and `Ctrl+A` on Windows and
 * Linux. `Ctrl` and `Cmd` with it archive on macOS, as `mailChord` says.
 */
export function selectsEverything(event: Pressed): boolean {
  return isChordOf("a", event);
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
