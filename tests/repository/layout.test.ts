import { describe, expect, it } from "vitest";

import { tree } from "./tree";

type Folder = { directories: string[]; files: string[] };

/**
 * What the root holds: what a tool reads from there, and nothing else. An entry added here is a
 * change to the row of `AGENTS.md`, section 1, that says what the root holds.
 */
const ROOT: Folder = {
  directories: [".cargo", ".github", "crates", "docker", "docs", "mocks", "scripts", "src", "src-tauri", "tests"],
  files: [
    ".gitattributes",
    ".gitignore",
    ".gitleaks.toml",
    "AGENTS.md",
    "CLAUDE.md",
    "Cargo.lock",
    "Cargo.toml",
    "LICENSE",
    "README.md",
    "components.json",
    "index.html",
    "package-lock.json",
    "package.json",
    "rust-toolchain.toml",
    "tsconfig.json",
    "tsconfig.node.json",
    "vite.config.ts",
  ],
};

/** What `scripts/` holds: a folder for each purpose, and no file. */
const SCRIPTS: Folder = {
  directories: ["checks", "dev", "licences", "lib", "mail-server", "release", "vm"],
  files: [],
};

const files = tree();

/** The directories and files directly inside `folder`, as the next commit would hold them. */
function entries(folder: string): Folder {
  const prefix = folder === "" ? "" : `${folder}/`;
  const directories = new Set<string>();
  const found = new Set<string>();
  for (const file of files) {
    if (!file.startsWith(prefix)) continue;
    const rest = file.slice(prefix.length);
    const slash = rest.indexOf("/");
    if (slash === -1) found.add(rest);
    else directories.add(rest.slice(0, slash));
  }
  return { directories: [...directories], files: [...found] };
}

/** What `folder` holds and its list does not name, and what the list names and it does not hold. */
function compare(folder: string, list: Folder): { unexpected: string[]; missing: string[] } {
  const prefix = folder === "" ? "" : `${folder}/`;
  const name = (entries: string[], end: string) => entries.map((entry) => `${prefix}${entry}${end}`);
  const held = entries(folder);
  const has = new Set([...name(held.directories, "/"), ...name(held.files, "")]);
  const named = new Set([...name(list.directories, "/"), ...name(list.files, "")]);
  return {
    unexpected: [...has].filter((entry) => !named.has(entry)).sort(),
    missing: [...named].filter((entry) => !has.has(entry)).sort(),
  };
}

describe("the layout of the tree", () => {
  it("the root holds what a tool reads from there, and nothing else", () => {
    expect(compare("", ROOT)).toEqual({ unexpected: [], missing: [] });
  });

  it("scripts/ holds a folder for each purpose, and no file at its top", () => {
    expect(compare("scripts", SCRIPTS)).toEqual({ unexpected: [], missing: [] });
  });
});
