import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { root } from "./tree";

/**
 * The words by which the core knows that a message mentions an attachment, a file for each language
 * in `crates/lyonoyl-domain/src/attachment/mentioned/words/`. A language joins them with its
 * catalog: without its words, a message written in it goes out without the file it speaks of, and
 * nothing asks.
 */

const kept = join(root, "crates/lyonoyl-domain/src/attachment/mentioned");
const languages = readdirSync(join(root, "src/shared/i18n/locales"))
  .filter((name) => name.endsWith(".json"))
  .map((name) => name.replace(/\.json$/, ""))
  .sort();
const files = readdirSync(join(kept, "words")).sort();

/** The phrases of a file, with the words it gives a name written out where the name stands. */
function phrasesOf(lines: string[]): string[] {
  const named: [string, string][] = [];
  const phrases: string[] = [];
  for (const line of lines) {
    const whole = named.reduce((text, [name, words]) => text.split(name).join(words), line);
    const [name, words] = whole.split(" = ");
    if (name !== undefined && words !== undefined) named.push([name, words]);
    else phrases.push(whole);
  }
  return phrases;
}

/** What a phrase begins with, in every way it may be written, without the marks. */
function first(phrase: string): string[] {
  const words = (phrase.replace(/^!/, "").split(/[…|]/)[0] ?? "").replace(/\*/g, "").trim();
  return words.includes(" ") ? [words] : words.split("/");
}

describe("the words that mention an attachment", () => {
  it("are kept for every language the catalogs hold, and for no other", () => {
    expect(files).toEqual(languages.map((language) => `${language}.txt`));
  });

  it("are read by the core in every language they are kept for", () => {
    const read = readFileSync(join(kept, "phrases.rs"), "utf8").matchAll(
      /include_str!\("words\/([^"]+)"\)/g,
    );
    expect([...read].map(([, name]) => name).sort()).toEqual(files);
  });

  it.each(files)("stand on lines of their own, each once, in %s", (name) => {
    const text = readFileSync(join(kept, "words", name), "utf8");
    const lines = text.split("\n").slice(0, -1);

    expect(lines.length, "no words at all").toBeGreaterThan(0);
    expect(text.endsWith("\n"), "the last line does not end").toBe(true);
    // With a letter and its accent as two characters a word is never found: the text is asked
    // about with the two as one.
    expect(lines.filter((line) => line !== line.normalize("NFC"))).toEqual([]);
    expect(lines.filter((line) => line !== line.trim() || line === "")).toEqual([]);
    expect(lines.filter((line, at) => lines.indexOf(line) !== at)).toEqual([]);

    const names = lines.flatMap((line) => /^(\{[^{}]+\}) = /u.exec(line)?.[1] ?? []);
    const unused = names.filter((name) => lines.filter((line) => line.includes(name)).length < 2);
    expect(unused, "a name nothing uses").toEqual([]);

    const phrases = phrasesOf(lines);
    expect(phrases.filter((phrase) => /[{}=]/u.test(phrase)), "a name of nothing").toEqual([]);
    // Looked for by the two characters it begins with, a phrase of one is never found, and a part
    // with nothing in it is found everywhere.
    expect(phrases.filter((phrase) => first(phrase).some((word) => word.length < 2))).toEqual([]);
    const empty = /(^!?|…)\s*($|[|…])|(^|[\s!…])\/|\/($|[\s|…/])/u;
    expect(phrases.filter((phrase) => empty.test(phrase))).toEqual([]);
    // The mark for the end of a clause means it at the end of a phrase alone.
    expect(phrases.filter((phrase) => /\|./u.test(phrase))).toEqual([]);
  });
});
