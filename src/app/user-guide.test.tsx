import { readFileSync } from "node:fs";
import { join } from "node:path";

import { render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { createTranslator } from "@/shared/i18n";

import { Keys } from "./Keys";

/**
 * The user guide, held to the window it describes.
 *
 * A word the guide sets in bold inside a sentence names something on the screen, so it is a string
 * of the English catalog, letter for letter: a button renamed in the window fails here until the
 * guide calls it what the window does. Bold that opens a paragraph or a list item is the guide's
 * own lead, and is not the window's. The table of shortcuts is the list the window shows behind
 * `?`, row for row and in its order, with the keys as macOS writes them and as Windows and Linux do.
 */

const root = join(__dirname, "..", "..");
const GUIDE = readFileSync(
  join(root, "docs", "user-guide", "overview.md"),
  "utf8",
);

const FENCE = /^\s*(```|~~~)/;
/** What comes before a block's first word: a quote's mark, a list item's marker. */
const OPENING = /^\s*(?:>\s*)?(?:(?:[-*+]|\d+[.)])\s+)?/;

/** Every phrase set in bold inside a sentence, by line. Bold that opens a block is a lead, not one. */
function boldInSentences(
  markdown: string,
): { line: number; phrase: string }[] {
  const found: { line: number; phrase: string }[] = [];
  let fenced = false;
  markdown.split("\n").forEach((text, index) => {
    if (FENCE.test(text)) {
      fenced = !fenced;
      return;
    }
    if (fenced) return;
    const opens = text.match(OPENING)?.[0].length ?? 0;
    for (const bold of text.matchAll(/\*\*(.+?)\*\*/g)) {
      if (bold.index !== opens) found.push({ line: index + 1, phrase: bold[1] });
    }
  });
  return found;
}

/** Every string the English catalog holds, each form of a plural on its own. */
function catalogStrings(): Set<string> {
  const catalog = JSON.parse(
    readFileSync(
      join(root, "src", "shared", "i18n", "locales", "en.json"),
      "utf8",
    ),
  ) as Record<string, string | Record<string, string>>;
  return new Set(
    Object.values(catalog).flatMap((value) =>
      typeof value === "string" ? [value] : Object.values(value),
    ),
  );
}

/** A cell's keys: each way of pressing it, `or` between them, written as the window writes it. */
function keysIn(cell: string): string[] {
  return cell.split(" or ").map((way) => way.replace(/`/g, ""));
}

/** The guide's table of shortcuts, a row at a time. */
function listedShortcuts(): { mac: string[]; others: string[]; what: string }[] {
  const section =
    GUIDE.split("\n## ").find((one) => one.startsWith("Keyboard shortcuts\n")) ??
    "";
  return section
    .split("\n")
    .filter((text) => text.startsWith("|"))
    .slice(2)
    .map((row) => {
      const [mac = "", others = "", what = ""] = row
        .split("|")
        .slice(1, -1)
        .map((cell) => cell.trim());
      return { mac: keysIn(mac), others: keysIn(others), what };
    });
}

/** The list the window shows behind `?`, on the system the agent names. */
function shownShortcuts(agent: string): { keys: string[]; what: string }[] {
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue(agent);
  render(<Keys onClose={() => {}} t={createTranslator("en")} />);
  const what = screen
    .getAllByRole("definition")
    .map((done) => done.textContent ?? "");
  return screen.getAllByRole("term").map((pressed, at) => ({
    keys: (pressed.textContent ?? "").split(" · "),
    what: what[at] ?? "",
  }));
}

describe("the user guide", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("tells a lead of its own from a word of the window", () => {
    // The rule the tests below stand on, shown on a guide small enough to read here.
    const markdown = [
      "**A lead** opens a paragraph, and **Archive** sits inside it.",
      "- **A lead** opens an item, and **Archive** sits inside it.",
      "1. Press **Archive**.",
      "> **A lead** opens a quote.",
      "```",
      "**Fenced** is code, and nobody's word.",
      "```",
    ].join("\n");

    expect(boldInSentences(markdown)).toEqual([
      { line: 1, phrase: "Archive" },
      { line: 2, phrase: "Archive" },
      { line: 3, phrase: "Archive" },
    ]);
  });

  it("calls everything on the screen by the window's own words", () => {
    const strings = catalogStrings();
    const named = boldInSentences(GUIDE);

    // Something was read, so an empty list below means every word matched rather than none was found.
    expect(named.length).toBeGreaterThan(0);
    expect(named.filter(({ phrase }) => !strings.has(phrase))).toEqual([]);
  });

  it.each([
    ["macOS", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)", "mac"],
    ["Windows", "Mozilla/5.0 (Windows NT 10.0; Win64; x64)", "others"],
    ["Linux", "Mozilla/5.0 (X11; Linux x86_64)", "others"],
  ] as const)(
    "lists the shortcuts the window shows on %s, in its order",
    (_, agent, column) => {
      const listed = listedShortcuts().map((row) => ({
        keys: row[column],
        what: row.what,
      }));

      expect(listed).toEqual(shownShortcuts(agent));
    },
  );
});
