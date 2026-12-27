import { readFileSync } from "node:fs";
import { join, posix } from "node:path";

import { describe, expect, it } from "vitest";

import { root, tree } from "./tree";

/**
 * CodeQL reads the code as it ships and leaves the tests out. The Rust is read with `cfg(test)`
 * turned off, and every file only the tests compile or run is left out by the workflow's
 * `paths-ignore`: a Rust file whose module only `cfg(test)` declares is in no crate once that is off,
 * and CodeQL would still read it, as syntax alone. A test's made-up passwords and keys would each
 * stand there as a finding, and a real one would stand among them unseen. The list is held to the
 * tree both ways: every such file is left out, and nothing else is, so no part of the application
 * leaves CodeQL's sight by being added to it.
 */

const WORKFLOW = ".github/workflows/codeql.yml";

const read = (file: string) => readFileSync(join(root, file), "utf8");

/** The patterns listed under `paths-ignore:` in the workflow's CodeQL config, without their quotes. */
function pathsIgnore(text: string): string[] {
  const lines = text.split(/\r?\n/);
  const start = lines.findIndex((line) => /^\s*paths-ignore:\s*$/.test(line));
  const patterns: string[] = [];
  for (const line of start < 0 ? [] : lines.slice(start + 1)) {
    const item = /^\s*-\s+(\S.*?)\s*$/.exec(line);
    if (!item) break;
    patterns.push(item[1].replace(/^(["'])(.*)\1$/, "$2"));
  }
  return patterns;
}

const escape = (text: string) => text.replace(/[.+?^${}()|[\]\\]/g, "\\$&");

/**
 * A glob as GitHub's documentation says CodeQL reads one, and as Vitest reads its own: `**` stands
 * for any run of folders, or for everything when it ends the glob, and `*` for any run of characters
 * within one name.
 */
function globToRegExp(glob: string): RegExp {
  const parts = glob.split("/");
  const source = parts
    .map((part, at) => {
      const last = at === parts.length - 1;
      if (part === "**") return last ? ".*" : "(?:[^/]+/)*";
      const name = part.split("*").map(escape).join("[^/]*");
      return last ? name : `${name}/`;
    })
    .join("");
  return new RegExp(`^${source}$`);
}

/**
 * Whether a `paths-ignore` pattern takes a file. A pattern with no `*` is a path from the root: a
 * file, or a folder and everything it holds.
 */
function takes(pattern: string, file: string): boolean {
  if (!pattern.includes("*")) return file === pattern || file.startsWith(`${pattern}/`);
  return globToRegExp(pattern).test(file);
}

/** A glob with its braces spelled out: `*.{test,spec}.ts` is `*.test.ts` and `*.spec.ts`. */
function expand(glob: string): string[] {
  const brace = /\{([^{}]*)\}/.exec(glob);
  if (!brace) return [glob];
  const before = glob.slice(0, brace.index);
  const after = glob.slice(brace.index + brace[0].length);
  return brace[1].split(",").flatMap((choice) => expand(`${before}${choice}${after}`));
}

/** The strings of the list `key: [...]` in Vite's config, with a leading `./` taken off. */
function listIn(text: string, key: string): string[] {
  const list = new RegExp(`\\b${key}:\\s*\\[([^\\]]*)\\]`).exec(text);
  if (!list) return [];
  return [...list[1].matchAll(/"([^"]+)"/g)].map(([, item]) => item.replace(/^\.\//, ""));
}

/**
 * A `cfg` that holds only where the tests are compiled, or the fuzzer: `test`, `any(test, fuzzing)`,
 * or `all(…)` with `test` among its terms.
 */
const ONLY_IN_TESTS =
  /^#\[cfg\((?:test|any\(test, fuzzing\)|all\((?:[^()]*,\s*)?test\s*(?:,[^()]*)?\))\)\]$/;

/** The attributes and comments right above a line, nearest first. */
function attributesAbove(lines: string[], line: number): string[] {
  const found: string[] = [];
  for (let at = line - 1; at >= 0; at -= 1) {
    const text = lines[at].trim();
    if (!text.startsWith("#[") && !text.startsWith("//")) break;
    found.push(text);
  }
  return found;
}

/** The file a `mod name;` in `file` names, where Rust looks for it when no `#[path]` says otherwise. */
function moduleFile(file: string, name: string, sources: Map<string, string>): string {
  const beside = /(?:^|\/)(?:lib|main|mod|build)\.rs$/.test(file);
  const folder = beside ? posix.dirname(file) : file.replace(/\.rs$/, "");
  const flat = posix.join(folder, `${name}.rs`);
  return sources.has(flat) ? flat : posix.join(folder, name, "mod.rs");
}

/**
 * The Rust files only the tests compile, read off the source: a file whose module is declared under
 * a `cfg` that holds only in tests, by its own name or through `#[path]`, or whose declaring module
 * is itself only the tests'. A file no declaration names counts as compiled, so a module this cannot
 * read is never taken for a test's.
 */
function onlyTheTestsCompile(sources: Map<string, string>): Set<string> {
  const declarations = new Map<string, { by: string; tests: boolean }>();
  for (const [file, text] of sources) {
    const lines = text.split(/\r?\n/);
    lines.forEach((line, at) => {
      const declaration = /^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)\s*;/.exec(line);
      if (!declaration) return;
      const attributes = attributesAbove(lines, at);
      const path = attributes
        .map((attribute) => /^#\[path\s*=\s*"([^"]+)"\]$/.exec(attribute)?.[1])
        .find(Boolean);
      const named = path
        ? posix.join(posix.dirname(file), path)
        : moduleFile(file, declaration[1], sources);
      const tests = attributes.some((attribute) => ONLY_IN_TESTS.test(attribute));
      declarations.set(named, { by: file, tests });
    });
  }
  const testsAlone = (file: string, seen = new Set<string>()): boolean => {
    const declaration = declarations.get(file);
    if (declaration === undefined || seen.has(file)) return false;
    seen.add(file);
    return declaration.tests || testsAlone(declaration.by, seen);
  };
  return new Set([...sources.keys()].filter((file) => testsAlone(file)));
}

const files = tree();
const leftOut = pathsIgnore(read(WORKFLOW));
const isLeftOut = (file: string) => leftOut.some((pattern) => takes(pattern, file));
const rust = files.filter((file) => file.endsWith(".rs"));
const rustTests = onlyTheTestsCompile(new Map(rust.map((file): [string, string] => [file, read(file)])));
const vite = read("vite.config.ts");
const vitestRuns = listIn(vite, "include").flatMap(expand).map(globToRegExp);
const setUp = new Set(listIn(vite, "setupFiles"));

/**
 * What only the tests run: what Vitest runs and sets its tests up with, and everything in `tests/`,
 * which holds the repository's own tests, what they share, and the fixtures.
 */
const onlyTheTestsRun = (file: string) =>
  file.startsWith("tests/") || setUp.has(file) || vitestRuns.some((glob) => glob.test(file));

describe("CodeQL", () => {
  it("reads the Rust with cfg(test) turned off", () => {
    expect(read(WORKFLOW)).toMatch(/^\s*CODEQL_EXTRACTOR_RUST_OPTION_CARGO_CFG_OVERRIDES:\s*"-test"\s*$/m);
  });

  it("leaves out every Rust file only the tests compile", () => {
    expect(rustTests.size).toBeGreaterThan(0);
    expect([...rustTests].filter((file) => !isLeftOut(file))).toEqual([]);
  });

  it("leaves out every file only the tests run", () => {
    const run = files.filter(onlyTheTestsRun);
    expect(run.length).toBeGreaterThan(setUp.size);
    expect(run.filter((file) => !isLeftOut(file))).toEqual([]);
  });

  it("leaves out nothing else", () => {
    const other = files.filter((file) => isLeftOut(file) && !rustTests.has(file) && !onlyTheTestsRun(file));
    expect(other).toEqual([]);
  });

  it("takes a file with every pattern it lists", () => {
    expect(leftOut.length).toBeGreaterThan(0);
    expect(leftOut.filter((pattern) => !files.some((file) => takes(pattern, file)))).toEqual([]);
  });

  it("tells a module only the tests compile from one a build compiles", () => {
    const lib = [
      "#[cfg(test)]",
      "mod testing;",
      "mod a;",
      '#[cfg(any(test, feature = "x"))]',
      "pub mod scene;",
      "#[cfg(any(test, fuzzing))]",
      "mod asked;",
    ];
    const a = [
      "#[cfg(test)]",
      '#[path = "a_tests.rs"]',
      "mod tests;",
      '#[cfg(all(test, target_os = "macos"))]',
      "// Only on a Mac.",
      "mod mac;",
      "#[cfg(not(test))]",
      "mod live;",
      "pub(crate) mod b;",
    ];
    const sources = new Map([
      ["src/lib.rs", lib.join("\n")],
      ["src/testing/mod.rs", "pub(crate) mod helper;"],
      ["src/testing/helper.rs", ""],
      ["src/a.rs", a.join("\n")],
      ["src/asked.rs", ""],
      ["src/a_tests.rs", ""],
      ["src/a/mac.rs", ""],
      ["src/a/live.rs", ""],
      ["src/a/b/mod.rs", ""],
      ["src/scene.rs", ""],
      ["src/declared_nowhere.rs", ""],
    ]);
    expect([...onlyTheTestsCompile(sources)].sort()).toEqual([
      "src/a/mac.rs",
      "src/a_tests.rs",
      "src/asked.rs",
      "src/testing/helper.rs",
      "src/testing/mod.rs",
    ]);
  });

  it("reads a pattern as GitHub's documentation says CodeQL does", () => {
    const cases: [string, string, boolean][] = [
      ["**/tests.rs", "tests.rs", true],
      ["**/tests.rs", "src/a/tests.rs", true],
      ["**/tests.rs", "src/a/tests.rs.orig", false],
      ["**/*_tests.rs", "src/typed_tests.rs", true],
      ["**/*_tests.rs", "src/typed_test.rs", false],
      ["**/*.test.ts", "src/a.test.ts", true],
      ["**/*.test.ts", "src/a.test.tsx", false],
      ["src/testing", "src/testing/mod.rs", true],
      ["src/testing", "src/testing.rs", false],
      ["src/testing", "src/testing_more/mod.rs", false],
      ["tests", "src/tests/a.rs", false],
      ["src/**", "src/a/b.rs", true],
    ];
    expect(cases.map(([pattern, file]) => takes(pattern, file))).toEqual(cases.map(([, , taken]) => taken));
  });

  it("reads Vitest's globs with their braces spelled out", () => {
    expect(expand("src/**/*.{test,spec}.{ts,tsx}")).toEqual([
      "src/**/*.test.ts",
      "src/**/*.test.tsx",
      "src/**/*.spec.ts",
      "src/**/*.spec.tsx",
    ]);
    expect(globToRegExp("src/**/*.test.ts").test("src/a.test.ts")).toBe(true);
    expect(globToRegExp("src/**/*.test.ts").test("scripts/a.test.ts")).toBe(false);
  });
});
