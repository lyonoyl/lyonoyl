import { describe, expect, it } from "vitest";

import {
  addsToTheChoice,
  isPlainKey,
  mailChord,
  mailLetter,
  marksRead,
  opensSettings,
  pressedInAMenu,
  printsTheMessage,
  printsTheWindow,
  selectsEverything,
  somebodyIsTyping,
  takesBack,
  windowSign,
} from "./keys";

/** A key as a keyboard reports it: the place it has, what it writes there, and what is held with it. */
const pressed = (
  code: string,
  key: string,
  { meta = false, ctrl = false, shift = false, alt = false } = {},
) => ({ key, code, metaKey: meta, ctrlKey: ctrl, shiftKey: shift, altKey: alt });

describe("somebodyIsTyping", () => {
  function element(html: string): HTMLElement {
    const holder = document.createElement("div");
    holder.innerHTML = html;
    return holder.firstElementChild as HTMLElement;
  }

  it("says so for every field text goes into", () => {
    // A one-letter shortcut is a trap without this: `c` typed into a subject line would throw
    // away the message being written and open another.
    for (const html of [
      '<input type="text">',
      '<input type="email">',
      '<input type="password">',
      '<input type="search">',
      "<input>",
      "<textarea></textarea>",
      "<select></select>",
    ]) {
      expect(somebodyIsTyping(element(html)), html).toBe(true);
    }
  });

  it("says so for the composer's body, which is not a field at all", () => {
    const editable = element('<div contenteditable="true"></div>');

    expect(somebodyIsTyping(editable)).toBe(true);
  });

  it("does not say so for inputs that take no text", () => {
    // A button and a checkbox are inputs too. Treating them as typing would make the window's
    // keys dead wherever somebody had last clicked a control.
    for (const html of [
      '<input type="button">',
      '<input type="checkbox">',
      '<input type="radio">',
      '<input type="submit">',
      "<button></button>",
      "<div></div>",
    ]) {
      expect(somebodyIsTyping(element(html)), html).toBe(false);
    }
  });

  it("does not say so for nothing at all", () => {
    expect(somebodyIsTyping(null)).toBe(false);
  });
});

describe("pressedInAMenu", () => {
  it("says so for an open menu and for everything in it, and for nothing else", () => {
    const page = document.createElement("div");
    page.innerHTML =
      '<button id="outside"></button><div role="menu"><div role="menuitem"><span></span></div></div>';

    expect(pressedInAMenu(page.querySelector('[role="menu"]'))).toBe(true);
    expect(pressedInAMenu(page.querySelector('[role="menuitem"]'))).toBe(true);
    expect(pressedInAMenu(page.querySelector("span"))).toBe(true);
    expect(pressedInAMenu(page.querySelector("#outside"))).toBe(false);
    expect(pressedInAMenu(page)).toBe(false);
    expect(pressedInAMenu(null)).toBe(false);
  });
});

describe("isPlainKey", () => {
  it("refuses anything held with a system modifier", () => {
    // Cmd+C and Ctrl+C copy, on every one of the three systems. A window reading them as "write a
    // message" would take the clipboard away from everybody who uses it.
    for (const held of [
      { metaKey: true, ctrlKey: false, altKey: false },
      { metaKey: false, ctrlKey: true, altKey: false },
      { metaKey: false, ctrlKey: false, altKey: true },
    ]) {
      expect(isPlainKey(held)).toBe(false);
    }
  });

  it("accepts a letter pressed on its own", () => {
    expect(isPlainKey({ metaKey: false, ctrlKey: false, altKey: false })).toBe(
      true,
    );
  });
});

function pressingComma(
  over: Partial<Parameters<typeof opensSettings>[0]> = {},
) {
  return {
    code: "Comma",
    metaKey: false,
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    ...over,
  };
}

describe("opensSettings", () => {
  it("is the comma held with the key the system uses for a command", () => {
    expect(opensSettings(pressingComma({ metaKey: true }))).toBe(true);
    expect(opensSettings(pressingComma({ ctrlKey: true }))).toBe(true);
  });

  it("is not a comma somebody typed", () => {
    // Otherwise the settings open in the middle of a sentence.
    expect(opensSettings(pressingComma())).toBe(false);
  });

  it("is not the comma with something else held as well", () => {
    // Those belong to other commands, and answering them here takes one away.
    expect(
      opensSettings(pressingComma({ metaKey: true, shiftKey: true })),
    ).toBe(false);
    expect(opensSettings(pressingComma({ ctrlKey: true, altKey: true }))).toBe(
      false,
    );
  });

  it("asks which key was pressed rather than which letter it produced", () => {
    // On a Russian layout that key produces a Cyrillic letter. A person reaching for the same
    // place on the keyboard means the same thing, whatever their layout puts on it.
    expect(opensSettings(pressingComma({ metaKey: true }))).toBe(true);
    expect(opensSettings(pressingComma({ code: "KeyB", metaKey: true }))).toBe(
      false,
    );
  });

  it("is refused by the guard the window's other keys sit behind", () => {
    // Which is why it is answered before that guard rather than beside it: every other shortcut
    // here is a plain letter, and this one is the only one held with a command key.
    expect(isPlainKey(pressingComma({ metaKey: true }))).toBe(false);
  });
});

describe("printsTheMessage", () => {
  const pressing = (
    key: string,
    code: string,
    { meta = false, ctrl = false, shift = false, alt = false } = {},
  ) => ({ key, code, metaKey: meta, ctrlKey: ctrl, shiftKey: shift, altKey: alt });

  it("is P held with the key the system uses for a command, Cmd and Ctrl alike", () => {
    expect(printsTheMessage(pressing("p", "KeyP", { meta: true }))).toBe(true);
    expect(printsTheMessage(pressing("p", "KeyP", { ctrl: true }))).toBe(true);
  });

  it("is not a P somebody typed, nor P with Shift, Option or Alt", () => {
    expect(printsTheMessage(pressing("p", "KeyP"))).toBe(false);
    expect(printsTheMessage(pressing("P", "KeyP", { meta: true, shift: true }))).toBe(false);
    expect(printsTheMessage(pressing("p", "KeyP", { ctrl: true, alt: true }))).toBe(false);
  });

  it("is not P with Cmd and Ctrl together, which is another chord", () => {
    expect(printsTheMessage(pressing("p", "KeyP", { meta: true, ctrl: true }))).toBe(false);
  });

  it("is whichever key says P where the keyboard writes Latin letters", () => {
    // Dvorak has P where an American keyboard has R, which answers a message.
    expect(printsTheMessage(pressing("p", "KeyR", { meta: true }))).toBe(true);
    expect(printsTheMessage(pressing("l", "KeyP", { meta: true }))).toBe(false);
  });

  it("is the key in P's place where the keyboard writes another script", () => {
    expect(printsTheMessage(pressing("з", "KeyP", { meta: true }))).toBe(true);
    expect(printsTheMessage(pressing("щ", "KeyO", { ctrl: true }))).toBe(false);
  });

  it("is not any other chord the window answers", () => {
    expect(printsTheMessage(pressing("z", "KeyZ", { meta: true }))).toBe(false);
    expect(printsTheMessage(pressing(",", "Comma", { meta: true }))).toBe(false);
    expect(mailChord(pressing("p", "KeyP", { meta: true }))).toBeNull();
  });
});

describe("printsTheWindow", () => {
  const pressing = (
    key: string,
    code: string,
    { meta = false, ctrl = false, shift = false, alt = false } = {},
  ) => ({ key, code, metaKey: meta, ctrlKey: ctrl, shiftKey: shift, altKey: alt });

  it("is P held with the key the system uses for a command, with Shift and without", () => {
    expect(printsTheWindow(pressing("p", "KeyP", { ctrl: true }))).toBe(true);
    expect(printsTheWindow(pressing("p", "KeyP", { meta: true }))).toBe(true);
    expect(printsTheWindow(pressing("P", "KeyP", { ctrl: true, shift: true }))).toBe(true);
  });

  it("is the key in P's place where the keyboard writes another script", () => {
    expect(printsTheWindow(pressing("З", "KeyP", { ctrl: true, shift: true }))).toBe(true);
  });

  it("is not a P somebody typed, nor any other key", () => {
    expect(printsTheWindow(pressing("p", "KeyP"))).toBe(false);
    expect(printsTheWindow(pressing("P", "KeyP", { shift: true }))).toBe(false);
    expect(printsTheWindow(pressing("p", "KeyP", { ctrl: true, alt: true }))).toBe(false);
    expect(printsTheWindow(pressing("J", "KeyJ", { ctrl: true, shift: true }))).toBe(false);
  });
});

describe("takesBack", () => {
  const pressing = (
    key: string,
    code: string,
    { meta = false, ctrl = false, shift = false, alt = false } = {},
  ) => ({ key, code, metaKey: meta, ctrlKey: ctrl, shiftKey: shift, altKey: alt });

  it("is Z held with the key the system uses for a command, Cmd and Ctrl alike", () => {
    expect(takesBack(pressing("z", "KeyZ", { meta: true }))).toBe(true);
    expect(takesBack(pressing("z", "KeyZ", { ctrl: true }))).toBe(true);
  });

  it("is not a Z somebody typed", () => {
    expect(takesBack(pressing("z", "KeyZ"))).toBe(false);
  });

  it("is not Z with Shift, which goes the other way, nor with Option or Alt", () => {
    expect(takesBack(pressing("z", "KeyZ", { meta: true, shift: true }))).toBe(false);
    expect(takesBack(pressing("Z", "KeyZ", { ctrl: true, shift: true }))).toBe(false);
    expect(takesBack(pressing("z", "KeyZ", { meta: true, alt: true }))).toBe(false);
  });

  it("is not Z with Cmd and Ctrl together, which is another chord", () => {
    expect(takesBack(pressing("z", "KeyZ", { meta: true, ctrl: true }))).toBe(false);
  });

  it("is whichever key says Z on a keyboard that writes Latin letters", () => {
    // A German keyboard has Z where an American one has Y, and a French one where it has W: the
    // system undoes with the key that says Z, and on a French keyboard the key in Z's American
    // place closes the window.
    expect(takesBack(pressing("z", "KeyY", { meta: true }))).toBe(true);
    expect(takesBack(pressing("y", "KeyZ", { meta: true }))).toBe(false);
    expect(takesBack(pressing("z", "KeyW", { meta: true }))).toBe(true);
    expect(takesBack(pressing("w", "KeyZ", { meta: true }))).toBe(false);
  });

  it("is the key in Z's place on a keyboard that writes another script", () => {
    // A Russian keyboard has no Z, and the system reads its keys by the places they have on an
    // American one.
    expect(takesBack(pressing("я", "KeyZ", { meta: true }))).toBe(true);
    expect(takesBack(pressing("ч", "KeyX", { ctrl: true }))).toBe(false);
  });

  it("is not any other chord the window answers", () => {
    expect(takesBack(pressing("r", "KeyR", { meta: true }))).toBe(false);
    expect(takesBack(pressing(",", "Comma", { meta: true }))).toBe(false);
    expect(mailChord(pressing("z", "KeyZ", { meta: true }))).toBeNull();
  });
});

describe("mailChord", () => {
  /** The key at this place of an American keyboard, or the one `key` names, held with these. */
  const held = (
    code: string,
    { meta = false, ctrl = false, shift = false, alt = false } = {},
    key = /^Key(.)$/.exec(code)?.[1].toLowerCase() ?? code,
  ) => ({ key, code, metaKey: meta, ctrlKey: ctrl, shiftKey: shift, altKey: alt });

  it("reads the chords mail applications use, with Cmd and with Ctrl alike", () => {
    for (const command of [{ meta: true }, { ctrl: true }]) {
      expect(mailChord(held("KeyN", command))).toBe("compose");
      expect(mailChord(held("KeyR", command))).toBe("answer");
      expect(mailChord(held("KeyR", { ...command, shift: true }))).toBe("answerAll");
      expect(mailChord(held("KeyF", { ...command, shift: true }))).toBe("forward");
      expect(mailChord(held("KeyL", { ...command, shift: true }))).toBe("flag");
      expect(mailChord(held("KeyJ", { ...command, shift: true }))).toBe("junk");
      expect(mailChord(held("KeyM", { ...command, shift: true }))).toBe("moveTo");
      expect(mailChord(held("Backspace", command))).toBe("throwAway");
      expect(mailChord(held("Delete", command))).toBe("throwAway");
    }
  });

  it("archives with Ctrl and Cmd on macOS, and with Ctrl and Shift on Windows and Linux", () => {
    const mac = held("KeyA", { ctrl: true, meta: true });
    const elsewhere = held("KeyA", { ctrl: true, shift: true });

    expect(mailChord(mac, "mac")).toBe("archive");
    expect(mailChord(elsewhere, "mac")).toBeNull();
    for (const system of ["windows", "linux"] as const) {
      expect(mailChord(elsewhere, system)).toBe("archive");
      expect(mailChord(mac, system)).toBeNull();
    }
  });

  it("archives with those keys alone, neither fewer of them nor more", () => {
    for (const system of ["mac", "windows", "linux"] as const)
      for (const others of [
        {},
        { shift: true },
        { meta: true },
        { ctrl: true },
        { meta: true, shift: true },
        { ctrl: true, meta: true, shift: true },
        { ctrl: true, meta: true, alt: true },
        { ctrl: true, shift: true, alt: true },
      ])
        expect(
          mailChord(held("KeyA", others), system),
          `${system} ${JSON.stringify(others)}`,
        ).toBeNull();
  });

  it("reads the letter a keyboard writes, as the system does, wherever its key is", () => {
    // A French keyboard has M where an American one has the semicolon, and A where it has Q.
    const both = { meta: true, shift: true };
    expect(mailChord(held("Semicolon", both, "m"))).toBe("moveTo");
    expect(mailChord(held("Semicolon", both, "M"))).toBe("moveTo");
    expect(mailChord(held("KeyQ", { ctrl: true, meta: true }, "a"), "mac")).toBe(
      "archive",
    );
    expect(
      mailChord(held("KeyA", { ctrl: true, meta: true }, "q"), "mac"),
    ).toBeNull();
    // Dvorak has R where an American keyboard has O, and P where it has R.
    expect(mailChord(held("KeyO", { meta: true }, "r"))).toBe("answer");
    expect(mailChord(held("KeyR", { meta: true }, "p"))).toBeNull();
  });

  it("reads the key's place on a keyboard of another script", () => {
    expect(mailChord(held("KeyR", { meta: true }, "к"))).toBe("answer");
    expect(mailChord(held("KeyM", { ctrl: true, shift: true }, "Ь"))).toBe(
      "moveTo",
    );
    expect(
      mailChord(held("KeyA", { ctrl: true, shift: true }, "Ф"), "windows"),
    ).toBe("archive");
    // An Arabic one writes no letter at all on L with Shift held, and a Sinhala one none on Z.
    expect(mailChord(held("KeyL", { ctrl: true, shift: true }, "/"))).toBe(
      "flag",
    );
    expect(takesBack(held("KeyZ", { ctrl: true }, "'"))).toBe(true);
    // A Hindi one writes nothing there, and a Hebrew one nothing on J with Shift held.
    expect(takesBack(held("KeyZ", { ctrl: true }, "Unidentified"))).toBe(true);
    expect(
      mailChord(held("KeyJ", { ctrl: true, shift: true }, "Unidentified")),
    ).toBe("junk");
  });

  it("leaves a sign to the system on macOS, which writes a letter there on every keyboard", () => {
    // The question mark a French keyboard has where an American one has M asks for help.
    expect(mailChord(held("KeyM", { meta: true, shift: true }, "?"))).toBeNull();
    // Colemak has the semicolon in P's place, and Dvorak has it in Z's.
    expect(printsTheMessage(held("KeyP", { meta: true }, ";"))).toBe(false);
    expect(takesBack(held("KeyZ", { meta: true }, ";"))).toBe(false);
    // Dvorak for the left hand has the hyphen in A's.
    expect(
      mailChord(held("KeyA", { ctrl: true, meta: true }, "-"), "mac"),
    ).toBeNull();
  });

  it("leaves alone what is not one of them", () => {
    // Plain keys are the letters' business, Cmd+F is finding, and Option changes what a key is.
    expect(mailChord(held("KeyR"))).toBeNull();
    expect(mailChord(held("Backspace"))).toBeNull();
    expect(mailChord(held("KeyF", { meta: true }))).toBeNull();
    expect(mailChord(held("KeyN", { meta: true, shift: true }))).toBeNull();
    expect(mailChord(held("KeyL", { meta: true }))).toBeNull();
    expect(mailChord(held("KeyL", { shift: true }))).toBeNull();
    expect(mailChord(held("KeyL", { meta: true, shift: true, alt: true }))).toBeNull();
    expect(mailChord(held("KeyJ", { meta: true }))).toBeNull();
    expect(mailChord(held("KeyJ", { shift: true }))).toBeNull();
    expect(mailChord(held("KeyM", { meta: true }))).toBeNull();
    expect(mailChord(held("KeyM", { shift: true }))).toBeNull();
    expect(mailChord(held("KeyR", { meta: true, alt: true }))).toBeNull();
    expect(mailChord(held("KeyR", { meta: true, ctrl: true }))).toBeNull();
    expect(mailChord(held("KeyJ", { meta: true, ctrl: true, shift: true }))).toBeNull();
    expect(mailChord(held("Backspace", { meta: true, ctrl: true }))).toBeNull();
    expect(mailChord(held("Backspace", { meta: true, shift: true }))).toBeNull();
    expect(mailChord(held("KeyC", { meta: true }))).toBeNull();
    expect(mailChord(held("Comma", { meta: true }, ","))).toBeNull();
  });
});

describe("mailLetter", () => {
  const typed = (
    key: string,
    { meta = false, ctrl = false, shift = false, alt = false } = {},
  ) => ({
    key,
    code: `Key${key.toUpperCase()}`,
    metaKey: meta,
    ctrlKey: ctrl,
    shiftKey: shift,
    altKey: alt,
  });

  it("asks for what each letter stands for, typed alone", () => {
    expect(["c", "r", "a", "f", "n", "p"].map((key) => mailLetter(typed(key)))).toEqual([
      "compose",
      "answer",
      "answerAll",
      "forward",
      "nextUnread",
      "previousUnread",
    ]);
  });

  it("asks for nothing by any other key, nor by a letter with a key held", () => {
    for (const other of ["j", "k", "u", "x", "Escape", "constructor", ""])
      expect(mailLetter(typed(other)), other).toBeNull();
    for (const others of [{ meta: true }, { ctrl: true }, { alt: true }]) {
      expect(mailLetter(typed("n", others))).toBeNull();
      expect(mailLetter(pressed("KeyN", "т", others))).toBeNull();
    }
  });

  it("goes by the key's place on a keyboard of another script", () => {
    // A Russian one. Two of its letters look like Latin ones, and its а stands where F does.
    expect(
      [
        ["KeyC", "с"],
        ["KeyR", "к"],
        ["KeyA", "ф"],
        ["KeyF", "а"],
        ["KeyN", "т"],
        ["KeyP", "з"],
      ].map(([code, key]) => mailLetter(pressed(code, key))),
    ).toEqual([
      "compose",
      "answer",
      "answerAll",
      "forward",
      "nextUnread",
      "previousUnread",
    ]);
    // Greek, Arabic, Korean, a Thai mark written over a letter, a key that waits for the next one,
    // and one an input method has taken.
    for (const key of ["ν", "ر", "ㅜ", "ื", "Dead", "Process", "Unidentified"])
      expect(mailLetter(pressed("KeyN", key)), key).toBe("nextUnread");
  });

  it("asks for nothing by a key of another script that is no letter on an American keyboard", () => {
    for (const [code, key] of [
      ["Semicolon", "ж"],
      ["Comma", "б"],
      ["BracketLeft", "х"],
      ["", "т"],
    ])
      expect(mailLetter(pressed(code, key)), key).toBeNull();
  });

  it("goes by the letter on a keyboard that writes Latin ones, wherever its key is", () => {
    // A French keyboard has A where an American one has Q, and Dvorak has P where it has R.
    expect(mailLetter(pressed("KeyQ", "a"))).toBe("answerAll");
    expect(mailLetter(pressed("KeyA", "q"))).toBeNull();
    expect(mailLetter(pressed("KeyR", "p"))).toBe("previousUnread");
    expect(mailLetter(pressed("KeyN", "b"))).toBeNull();
  });

  it("leaves alone a key that has something of its own in a letter's place", () => {
    for (const [code, key] of [
      // Colemak, Turkish F, and Dvorak for one hand, each with the letter on another key.
      ["KeyP", ";"],
      ["KeyR", "ı"],
      ["KeyA", "-"],
      ["KeyP", "6"],
      // A Polish keyboard with AltGr held, which says nothing of itself.
      ["KeyN", "ń"],
      // A layout with a layer that moves about and deletes.
      ["KeyF", "ArrowRight"],
      ["KeyA", "Home"],
      ["KeyR", "Delete"],
    ])
      expect(mailLetter(pressed(code, key)), key).toBeNull();
  });

  it("answers with Caps Lock on, and not with Shift held", () => {
    expect(mailLetter(pressed("KeyN", "N"))).toBe("nextUnread");
    expect(mailLetter(pressed("KeyN", "Т"))).toBe("nextUnread");
    // With both, Windows writes the small letter.
    for (const key of ["N", "Т", "n"])
      expect(mailLetter(pressed("KeyN", key, { shift: true })), key).toBeNull();
  });
});

describe("marksRead", () => {
  it("is U in either case, by the letter or by its place on a keyboard of another script", () => {
    expect(marksRead(pressed("KeyU", "u"))).toBe(true);
    expect(marksRead(pressed("KeyU", "U", { shift: true }))).toBe(true);
    expect(marksRead(pressed("KeyU", "г"))).toBe(true);
    expect(marksRead(pressed("KeyU", "Г", { shift: true }))).toBe(true);
    // Dvorak has U where an American keyboard has F, and G where it has U.
    expect(marksRead(pressed("KeyF", "u"))).toBe(true);
    expect(marksRead(pressed("KeyU", "g"))).toBe(false);
  });

  it("is not another letter, nor U with Option, which waits there for a letter to put a mark on", () => {
    expect(marksRead(pressed("KeyN", "т"))).toBe(false);
    expect(marksRead(pressed("KeyU", "Dead", { alt: true }))).toBe(false);
    expect(marksRead(pressed("KeyU", "u", { alt: true }))).toBe(false);
  });
});

describe("windowSign", () => {
  it("goes to the search by the slash, wherever the keyboard writes it", () => {
    expect(windowSign(pressed("Slash", "/"))).toBe("search");
    // A German keyboard has it over the 7, and a Russian one of Windows over the backslash.
    expect(windowSign(pressed("Digit7", "/", { shift: true }))).toBe("search");
    expect(windowSign(pressed("Backslash", "/", { shift: true }))).toBe("search");
  });

  it("goes to the search by the key in the slash's place on a keyboard of another script", () => {
    // A Hindi keyboard has the slash on its number pad alone.
    expect(windowSign(pressed("Slash", "य"))).toBe("search");
    expect(windowSign(pressed("Slash", "य़", { shift: true }))).toBeNull();
    // One that writes a sign there has the slash elsewhere.
    expect(windowSign(pressed("Slash", "."))).toBeNull();
    expect(windowSign(pressed("Slash", "-"))).toBeNull();
  });

  it("opens the list of keys by the question mark, in the shape the keyboard writes", () => {
    for (const mark of ["?", "؟", "？"])
      expect(windowSign(pressed("Slash", mark, { shift: true })), mark).toBe("keys");
  });

  it("is nothing else, nor either of them with a system key held", () => {
    for (const other of ["", "a", "т", "Escape", "Slash", "//", "?!"])
      expect(windowSign(pressed("KeyN", other)), other).toBeNull();
    for (const others of [{ meta: true }, { ctrl: true }, { alt: true }]) {
      expect(windowSign(pressed("Slash", "/", others))).toBeNull();
      expect(windowSign(pressed("Slash", "?", others))).toBeNull();
      expect(windowSign(pressed("Slash", "य", others))).toBeNull();
    }
  });
});

describe("addsToTheChoice", () => {
  const click = (
    held: Partial<Record<"metaKey" | "ctrlKey" | "altKey", boolean>>,
  ) => ({
    metaKey: false,
    ctrlKey: false,
    altKey: false,
    ...held,
  });

  it("adds with Cmd on macOS, where a click with Ctrl opens the row's menu instead", () => {
    expect(addsToTheChoice(click({ metaKey: true }), "mac")).toBe(true);
    expect(addsToTheChoice(click({ ctrlKey: true }), "mac")).toBe(false);
    expect(
      addsToTheChoice(click({ metaKey: true, ctrlKey: true }), "mac"),
    ).toBe(false);
  });

  it("adds with Ctrl on Windows and Linux, and not with the system key", () => {
    for (const system of ["windows", "linux"] as const) {
      expect(addsToTheChoice(click({ ctrlKey: true }), system)).toBe(true);
      expect(addsToTheChoice(click({ metaKey: true }), system)).toBe(false);
    }
  });

  it("adds nothing with a plain click, nor with Option or Alt held", () => {
    expect(addsToTheChoice(click({}), "mac")).toBe(false);
    expect(addsToTheChoice(click({ metaKey: true, altKey: true }), "mac")).toBe(
      false,
    );
    expect(
      addsToTheChoice(click({ ctrlKey: true, altKey: true }), "windows"),
    ).toBe(false);
  });
});

describe("selectsEverything", () => {
  const pressing = (
    key: string,
    code: string,
    held: Partial<
      Record<"metaKey" | "ctrlKey" | "altKey" | "shiftKey", boolean>
    > = {},
  ) => ({
    key,
    code,
    metaKey: false,
    ctrlKey: false,
    altKey: false,
    shiftKey: false,
    ...held,
  });

  it("selects everything with Cmd+A, and with Ctrl+A", () => {
    expect(selectsEverything(pressing("a", "KeyA", { metaKey: true }))).toBe(
      true,
    );
    expect(selectsEverything(pressing("a", "KeyA", { ctrlKey: true }))).toBe(
      true,
    );
  });

  it("reads the letter where the layout writes Latin letters, and the key's place elsewhere", () => {
    // On a French keyboard A sits where Q sits on an American one.
    expect(selectsEverything(pressing("a", "KeyQ", { metaKey: true }))).toBe(
      true,
    );
    expect(selectsEverything(pressing("q", "KeyA", { metaKey: true }))).toBe(
      false,
    );
    expect(selectsEverything(pressing("ф", "KeyA", { metaKey: true }))).toBe(
      true,
    );
  });

  it("is a plain letter A without the command key, and nothing with Shift or Option", () => {
    expect(selectsEverything(pressing("a", "KeyA"))).toBe(false);
    expect(
      selectsEverything(
        pressing("A", "KeyA", { metaKey: true, shiftKey: true }),
      ),
    ).toBe(false);
    expect(
      selectsEverything(pressing("a", "KeyA", { metaKey: true, altKey: true })),
    ).toBe(false);
  });

  it("is not Cmd and Ctrl with A together, which archive on macOS", () => {
    expect(
      selectsEverything(
        pressing("a", "KeyA", { metaKey: true, ctrlKey: true }),
      ),
    ).toBe(false);
  });
});
