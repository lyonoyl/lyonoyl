import { describe, expect, it } from "vitest";

import shared from "../../../tests/fixtures/links-in-text.json";
import { linksIn } from "./links";

/** How many times longer the second text timed is than the first. */
const LONGER = 16;

/**
 * The most a text sixteen times as long may cost, as a multiple of what the shorter one costs, for
 * the cost to follow the length: about sixteen where each character is read a bounded number of
 * times, two hundred and fifty-six where each is read again for every one before it, and room
 * between the two for a longer text that no longer fits a cache the shorter one did.
 */
const AS_THE_LENGTH = 64;

/**
 * How many times as long `read` takes over a text sixteen times as long. A time in milliseconds is
 * a claim about one machine, and the same work takes three times as long on a slower one, or on a
 * fast one busy with the rest of the suite; how the time grows is a claim about the work. Each text
 * is read three times, the two in turn so that both meet the same machine, and each counts at its
 * fastest: a first read pays for warming up, and a busy moment only ever makes a read slower.
 */
function growth(make: (units: number) => string, read: (text: string) => void, units: number) {
  const timed = (text: string) => {
    const began = performance.now();
    read(text);
    return performance.now() - began;
  };
  const short = make(units);
  const long = make(units * LONGER);
  let shortTook = Infinity;
  let longTook = Infinity;
  for (let round = 0; round < 3; round += 1) {
    shortTook = Math.min(shortTook, timed(short));
    longTook = Math.min(longTook, timed(long));
  }
  return longTook / shortTook;
}

describe("growth, the measure the cost tests below are held to", () => {
  it("keeps work that reads each character once under the bound", () => {
    let sum = 0;
    const grew = growth(
      (units) => "a".repeat(units),
      (text) => {
        for (let at = 0; at < text.length; at += 1) sum += text.charCodeAt(at);
      },
      1 << 14,
    );

    expect(sum).toBeGreaterThan(0);
    expect(grew).toBeLessThan(AS_THE_LENGTH);
  });

  it("puts work that reads everything before a character again past the bound", () => {
    let sum = 0;
    const grew = growth(
      (units) => "a".repeat(units),
      (text) => {
        for (let at = 0; at < text.length; at += 1) {
          for (let before = 0; before < at; before += 1) sum += text.charCodeAt(before);
        }
      },
      1 << 9,
    );

    expect(sum).toBeGreaterThan(0);
    expect(grew).toBeGreaterThan(AS_THE_LENGTH);
  });
});

describe("linksIn", () => {
  it("finds every shared example where the core finds it", () => {
    // The core links these in plain-text mail, in the markup it sends beside a message's text, and
    // above a message passed on in its own form; the composer marks them as they are typed, and a
    // message sent from here links them before its copy is read back. Answering the same examples
    // is what keeps a mark from promising a link the message will not have.
    expect(shared.cases.length).toBeGreaterThan(20);

    for (const example of shared.cases) {
      const written = linksIn(example.text).map(({ start, end }) =>
        example.text.slice(start, end),
      );
      expect(written, example.text).toEqual(
        example.links.map((link) => link.written),
      );
    }
  });

  it("finds nothing in nothing", () => {
    expect(linksIn("")).toEqual([]);
    expect(linksIn(" \n\t")).toEqual([]);
  });

  it("counts in the string's own units, so a slice is the address as written", () => {
    // A letter outside the first plane takes two, and an address after one starts two along.
    const text = "\u{1F600} https://example.com/a";

    expect(linksIn(text)).toEqual([{ start: 3, end: text.length }]);
  });

  it("keeps its place past a letter whose lower case is longer", () => {
    // Lower-cased whole, this text would grow by one under the capital I with a dot, and every
    // position after it would point one place late.
    const text = "İ https://example.com/a";

    const [link] = linksIn(text);
    expect(text.slice(link!.start, link!.end)).toBe("https://example.com/a");
  });

  it("costs what the text's length costs, made of almost addresses", () => {
    const grew = growth(
      (units) => "xwww.".repeat(units),
      (text) => expect(linksIn(text)).toEqual([]),
      1 << 12,
    );

    expect(grew).toBeLessThan(AS_THE_LENGTH);
  });

  it("costs what the text's length costs, made of almost names", () => {
    // A name is read once, from where one can start, and never from inside one read already.
    const chunk = `${"a,".repeat(63)}${")".repeat(128)} `;
    for (const [madeOf, make] of [
      ["a)", (units: number) => "a)".repeat(units)],
      ["a'", (units: number) => "a'".repeat(units)],
      ["a,)", (units: number) => chunk.repeat(Math.floor((2 * units) / chunk.length))],
      ["a@", (units: number) => "a@".repeat(units)],
      ["a.", (units: number) => "a.".repeat(units)],
      ["a@b", (units: number) => `a@${"b".repeat(2 * units)}`],
      ["a.@", (units: number) => `${"a.".repeat(units)}@`],
    ] as const) {
      const grew = growth(make, (text) => expect(linksIn(text), madeOf).toEqual([]), 1 << 14);

      expect(grew, madeOf).toBeLessThan(AS_THE_LENGTH);
    }
  });

  it("costs what the text's length costs, with a run of marks after an address", () => {
    // The brackets an address holds are counted once, and nothing is copied as its end moves back.
    // Counted or copied again for every mark left behind, a megabyte of them would take hours.
    for (const mark of [")", "]", ".", "?"]) {
      const grew = growth(
        (units) => `https://example.com/${mark.repeat(units)}`,
        (text) =>
          expect(linksIn(text), mark).toEqual([
            { start: 0, end: "https://example.com/".length },
          ]),
        1 << 14,
      );

      expect(grew, mark).toBeLessThan(AS_THE_LENGTH);
    }
  });

  it("costs what the text's length costs, made of beginnings that open nothing", () => {
    // A beginning that opens nothing is read to where its stretch stops and handed to the parser,
    // so a stretch is read for four of them and no more. Read for every one, a megabyte of them
    // would take hours.
    for (const beginning of ["www.", "http://", "https://", "mailto:"]) {
      const grew = growth(
        (units) => `${beginning}%)`.repeat(Math.floor(units / (beginning.length + 2))),
        (text) => expect(linksIn(text), beginning).toEqual([]),
        1 << 15,
      );

      expect(grew, beginning).toBeLessThan(AS_THE_LENGTH);
    }
  });
});
