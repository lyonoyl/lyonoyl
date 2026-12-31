import { readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { root } from "./tree";

/**
 * The fuzzer in `tests/fuzz/` is a workspace of its own, so that nothing the product builds, tests
 * or ships compiles libFuzzer, and a workspace of its own has a lock of its own. A fuzzer that read
 * messages with another version of a parser would prove nothing about the one the product ships, so
 * the two locks hold the same version of everything both name.
 *
 * Levelled after a dependency changes, or the version is raised, by copying the product's lock over
 * the fuzzer's and running
 * `cargo metadata --manifest-path tests/fuzz/Cargo.toml --format-version 1`, which keeps what the
 * fuzzer uses and adds what only it does.
 */

/** What only the fuzzer brings in: itself, libFuzzer, and what libFuzzer's crate is built with. */
const ONLY_THE_FUZZERS = ["arbitrary", "jobserver", "libfuzzer-sys", "lyonoyl-fuzz"];

/** What the product's own crate asks for to be tested and not to be built, which no other lock has. */
const ONLY_ITS_TESTS = ["tokio-test"];

/** Every package a lock names, as its name, its version, and the checksum it is held to. */
function locked(file: string): { name: string; whole: string }[] {
  const text = readFileSync(join(root, file), "utf8");
  return text
    .split(/^\[\[package\]\]$/m)
    .slice(1)
    .map((entry) => {
      const field = (key: string) => new RegExp(`^${key} = "([^"]*)"$`, "m").exec(entry)?.[1] ?? "";
      const name = field("name");
      return { name, whole: [name, field("version"), field("checksum")].join(" ").trim() };
    });
}

/** What a lock says the product's own crate asks for, by name. */
function askedFor(file: string): string[] {
  const entries = readFileSync(join(root, file), "utf8").split(/^\[\[package\]\]$/m);
  const own = entries.find((entry) => /^name = "lyonoyl"$/m.test(entry)) ?? "";
  return Array.from(own.matchAll(/^ "([^" ]+)/gm), ([, name]) => name).sort();
}

/** What a workflow installs on Linux for a build to link against. */
function installedBy(workflow: string): string[] {
  const text = readFileSync(join(root, ".github/workflows", workflow), "utf8");
  const list = /apt-get install -y --no-install-recommends \\\n([\s\S]*?)\n\s*\n/.exec(text)?.[1] ?? "";
  return list.split(/[\s\\]+/).filter(Boolean);
}

describe("the fuzzer", () => {
  const product = new Set(locked("Cargo.lock").map(({ whole }) => whole));
  const fuzzer = locked("tests/fuzz/Cargo.lock");

  it("reads messages with the versions the product is built with", () => {
    expect(fuzzer.length).toBeGreaterThan(ONLY_THE_FUZZERS.length);
    const others = fuzzer.filter(({ whole }) => !product.has(whole));
    expect(others.map(({ name }) => name).sort()).toEqual(ONLY_THE_FUZZERS);
  });

  it("knows everything the product's own crate asks for", () => {
    // A crate that something else brings in already is no new package once the product asks for it
    // too, so the versions agree over a lock that is behind.
    const product = askedFor("Cargo.lock");
    expect(product).toContain("mail-parser");
    expect([...askedFor("tests/fuzz/Cargo.lock"), ...ONLY_ITS_TESTS].sort()).toEqual(product);
  });

  it("is built on GitHub against what the checks install there", () => {
    const libraries = installedBy("ci.yml");
    expect(libraries).toContain("libwebkit2gtk-4.1-dev");
    expect(installedBy("fuzz.yml")).toEqual(libraries);
  });

  it("is no part of the product's workspace", () => {
    const names = locked("Cargo.lock").map(({ name }) => name);
    expect(names.filter((name) => ONLY_THE_FUZZERS.includes(name))).toEqual([]);
  });
});
