import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join, posix } from "node:path";

import { describe, expect, it } from "vitest";

import { root, tree } from "./tree";

/**
 * Every path written in the tree leads somewhere. A file that moves leaves its old path behind in a
 * script, a rule, a document, or a link, and nothing else notices: a gate that reads a directory
 * that is gone finds nothing to refuse and passes, and a reader follows a link to nothing.
 *
 * Two rules. A relative link in a Markdown file leads to a file or a directory, read from that
 * file's own directory; the anchor after `#` is not checked. And a path written anywhere else—text
 * that starts with a directory at the root and a `/`—names a file there, a directory, the start of
 * a path there, as a pattern's prefix does, or what `.gitignore` keeps out because a build writes it.
 *
 * The second reads neither data—the corpus, the scenes, the catalogs, the license lists and the
 * licenses copied into the tree, the lock files—nor tests, which make paths up on purpose and fail
 * on their own when a real one breaks.
 */

/** Data, which nobody reads as directions to a file. */
const DATA = [
  /^tests\/fixtures\//,
  /^mocks\//,
  /^src\/shared\/i18n\/locales\//,
  /^src-tauri\/licences\/((collected|npm|rust|vendored)\.json$|copied\/)/,
  /(^|\/)(Cargo\.lock|package-lock\.json)$/,
];

/** Tests, which make paths up on purpose. */
const TESTS = [
  /\.test\./,
  /(^|\/)tests\.rs$/,
  /_tests\.rs$/,
  /^src-tauri\/src\/testing\/(accounts|rendering|scale|sending|transcripts)\.rs$/,
];

/** The paths that lead nowhere on purpose, each with the file it is written in and why. */
const ON_PURPOSE = [
  {
    file: "scripts/checks/layering.sh",
    path: "src/components",
    why: "the directory the gate refuses under src/, named in the comment on that rule",
  },
  {
    file: "scripts/checks/failed-tests.mjs",
    path: "src/lib.rs",
    why: "cargo's own form of a path, relative to the crate whose test failed",
  },
];

const FENCE = /^\s*(```|~~~)/;
/** Code inside a line, which shows a link rather than being one. */
const CODE = /(`+)[\s\S]*?\1/g;
const LINKS = [
  /\]\(\s*<?([^)\s>]+)/g,
  /^\s*\[[^\]]+\]:\s*<?([^\s>]+)/g,
  /\b(?:href|src)\s*=\s*"([^"]*)"/g,
  /\b(?:href|src)\s*=\s*'([^']*)'/g,
];

/** A pattern's own syntax, which ends the path written before it. */
const SYNTAX = /[(?|\\[+]/;
/** What stands for a name rather than being one, so the text around it is no path. */
const STANDS_FOR = /[<>*{}$…]/;

const files = tree();
const all = new Set(files);

/** Whether some file's path starts with this text. */
function begins(text: string): boolean {
  let low = 0;
  let high = files.length;
  while (low < high) {
    const middle = (low + high) >> 1;
    if (files[middle] < text) low = middle + 1;
    else high = middle;
  }
  return low < files.length && files[low].startsWith(text);
}

/** A file as text, or nothing for one that is not text. */
function text(file: string): string | undefined {
  const bytes = readFileSync(join(root, file));
  if (bytes.includes(0)) return undefined;
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return undefined;
  }
}

/** Where a link leads, as a path from the root, or nothing for one that leaves the repository. */
function destination(file: string, link: string): string | undefined {
  if (/^[a-z][a-z0-9+.-]*:/i.test(link) || link.startsWith("#") || link.startsWith("//")) {
    return undefined;
  }
  const bare = link.split("#")[0].split("?")[0];
  if (!bare) return undefined;
  let decoded = bare;
  try {
    decoded = decodeURIComponent(bare);
  } catch {
    // A percent sign that starts no escape is a percent sign.
  }
  const path = decoded.startsWith("/")
    ? posix.normalize(decoded.slice(1))
    : posix.join(posix.dirname(file), decoded);
  return path.replace(/\/+$/, "");
}

/** Every link in a Markdown file, by line, outside code. */
function links(markdown: string): { line: number; link: string }[] {
  const found: { line: number; link: string }[] = [];
  let fenced = false;
  markdown.split("\n").forEach((raw, index) => {
    if (FENCE.test(raw)) {
      fenced = !fenced;
      return;
    }
    if (fenced) return;
    const line = raw.replace(CODE, "");
    for (const pattern of LINKS) {
      for (const match of line.matchAll(pattern)) found.push({ line: index + 1, link: match[1] });
    }
  });
  return found;
}

/** The directories at the root, longest first, as they appear in a pattern. */
const DIRECTORIES = [...new Set(files.filter((f) => f.includes("/")).map((f) => f.split("/")[0]))]
  .sort((a, b) => b.length - a.length)
  .map((directory) => directory.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));

/** Text that starts with a directory at the root and a `/`, up to what ends a path in prose. */
const WRITTEN = new RegExp(
  `(?<![\\w./@~$-])(?:\\./)?((?:${DIRECTORIES.join("|")})/[^\\s"'\`),;:#\\]]*)`,
  "g",
);

/** Every path written in a file, by line, as it reads once a pattern's syntax is cut off. */
function paths(contents: string): { line: number; path: string }[] {
  const found: { line: number; path: string }[] = [];
  contents.split("\n").forEach((line, index) => {
    for (const match of line.matchAll(WRITTEN)) {
      let path = match[1];
      const cut = path.search(SYNTAX);
      if (cut >= 0) path = path.slice(0, cut);
      if (STANDS_FOR.test(path)) continue;
      found.push({ line: index + 1, path: path.replace(/[./]+$/, "") });
    }
  });
  return found;
}

/** Which of these `.gitignore` keeps out of the tree. */
function ignored(candidates: string[]): Set<string> {
  if (candidates.length === 0) return new Set();
  const answer = spawnSync("git", ["check-ignore", "--no-index", "--stdin"], {
    cwd: root,
    input: candidates.join("\n"),
    encoding: "utf8",
  });
  return new Set(answer.stdout.split("\n").filter(Boolean));
}

type Written = { file: string; line: number; path: string };

let read: { written: number; nowhere: Written[] } | undefined;

/** How many paths are written outside data and tests, and those that lead nowhere. */
function written(): { written: number; nowhere: Written[] } {
  if (read) return read;
  let count = 0;
  const unresolved: Written[] = [];
  for (const file of files) {
    if (DATA.some((pattern) => pattern.test(file)) || TESTS.some((pattern) => pattern.test(file))) {
      continue;
    }
    const contents = text(file);
    if (contents === undefined) continue;
    for (const { line, path } of paths(contents)) {
      count++;
      if (!all.has(path) && !begins(path)) unresolved.push({ file, line, path });
    }
  }
  const kept = ignored([...new Set(unresolved.map(({ path }) => path))]);
  read = { written: count, nowhere: unresolved.filter(({ path }) => !kept.has(path)) };
  return read;
}

describe("the paths written in the tree", () => {
  it("every relative link in a Markdown file leads to a file or a directory", () => {
    const dead: string[] = [];
    let followed = 0;
    for (const file of files.filter((f) => f.endsWith(".md"))) {
      const contents = text(file);
      if (contents === undefined) continue;
      for (const { line, link } of links(contents)) {
        const path = destination(file, link);
        if (path === undefined) continue;
        followed++;
        if (!all.has(path) && !begins(`${path}/`)) dead.push(`${file}:${line}: ${link}`);
      }
    }

    // A pattern that matched nothing would pass for a tree with nothing broken.
    expect(followed).toBeGreaterThan(100);
    expect(dead).toEqual([]);
  });

  it("every path written outside data and tests leads somewhere", () => {
    const { written: count, nowhere } = written();
    const dead = nowhere
      .filter(({ file, path }) => !ON_PURPOSE.some((known) => known.file === file && known.path === path))
      .map(({ file, line, path }) => `${file}:${line}: ${path}`);

    expect(count).toBeGreaterThan(400);
    expect(dead).toEqual([]);
  });

  it("each path that leads nowhere on purpose is still written where this list says", () => {
    const found = written().nowhere;
    const gone = ON_PURPOSE.filter(
      (known) => !found.some(({ file, path }) => known.file === file && known.path === path),
    ).map(({ file, path }) => `${file}: ${path}`);

    expect(gone).toEqual([]);
  });
});
