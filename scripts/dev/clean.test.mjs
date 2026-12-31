import { execFileSync } from "node:child_process";
import {
  chmodSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, describe, expect, it } from "vitest";

import { IDENTIFIER, NAME, leftovers, takeAwayTheLeftovers } from "./clean.mjs";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
const FOLDERS = "src-tauri/src/bootstrap/mod.rs";
const KEYCHAIN = "src-tauri/src/infrastructure/secure_storage/mod.rs";

/**
 * What the core gives `constant` right under `#[cfg(<cfg>)]`, read off its source however rustfmt
 * lays the attribute out; nothing when it gives nothing there.
 */
function given(file, cfg, constant) {
  const flat = readFileSync(join(root, file), "utf8")
    .replace(/\s+/g, " ")
    .replace(/\( /g, "(")
    .replace(/,? \)/g, ")");
  const marker = `#[cfg(${cfg})] const ${constant}: &str = "`;
  const at = flat.indexOf(marker);
  if (at < 0) return undefined;
  const from = at + marker.length;
  return flat.slice(from, flat.indexOf('"', from));
}

const real = {
  folder: given(
    FOLDERS,
    'all(not(target_os = "linux"), not(feature = "screenshots"), not(feature = "clean"))',
    "DATA_DIRECTORY",
  ),
  service: given(KEYCHAIN, 'not(feature = "clean")', "SERVICE"),
  identifier: JSON.parse(readFileSync(join(root, "src-tauri/tauri.conf.json"), "utf8")).identifier,
};

describe("the application at its first start", () => {
  it("keeps its profile in the folder the core names under the clean feature", () => {
    expect(given(FOLDERS, 'all(not(target_os = "linux"), feature = "clean")', "DATA_DIRECTORY")).toBe(
      NAME,
    );
  });

  it("files its secrets under the name the core gives them under the clean feature", () => {
    expect(given(KEYCHAIN, 'feature = "clean"', "SERVICE")).toBe(NAME);
  });

  // What is taken away afterwards is found by this name, so the real application's must not be
  // found by it, as the whole name or as a part of one.
  it("shares its name with nothing of the real application's, whole or in part", () => {
    expect(real.folder).toBe("Lyonoyl Mail");
    expect(real.service).toBe("Lyonoyl Mail");
    expect(real.folder.includes(NAME)).toBe(false);
    expect(real.service.includes(NAME)).toBe(false);
  });

  it("is another application to the system, named after the real one", () => {
    expect(IDENTIFIER).not.toBe(real.identifier);
    expect(IDENTIFIER.startsWith(`${real.identifier}.`)).toBe(true);
  });

  it("leaves things only in the Library and the folders macOS gives the person, each under a name of its own", () => {
    const home = join(sep, "home-for-a-test");
    const library = join(home, "Library") + sep;
    const system = { cache: join(sep, "folders-for-a-test", "C"), temp: join(sep, "folders-for-a-test", "T") };
    const places = leftovers(home, system);

    const within = [library, system.cache + sep, system.temp + sep];
    const outside = places.filter((path) => !within.some((folder) => path.startsWith(folder)));
    const namedOtherwise = places
      .map((path) => basename(path))
      .filter((name) => name !== NAME && name !== IDENTIFIER && !name.startsWith(`${IDENTIFIER}.`));

    expect(places).toContain(join(library, "Application Support", NAME));
    expect(places).toContain(join(system.cache, IDENTIFIER));
    expect(places).toContain(join(system.temp, IDENTIFIER));
    expect(outside).toEqual([]);
    expect(namedOtherwise).toEqual([]);
  });

  // `getconf` answers nothing when it cannot say: what follows would then be a folder named after
  // this build in whatever folder the command was started from.
  it("takes nothing outside the Library when macOS names no folder of its own", () => {
    const home = join(sep, "home-for-a-test");
    const library = join(home, "Library") + sep;

    for (const system of [{}, { cache: "", temp: undefined }, { cache: "C", temp: "relative/T" }]) {
      expect(leftovers(home, system).filter((path) => !path.startsWith(library))).toEqual([]);
    }
  });
});

// Windows has no folder its owner cannot change, and root is refused nothing: neither can show what
// a read-only folder keeps from a plain removal.
describe.skipIf(process.platform === "win32" || process.getuid?.() === 0)("what a run left, taken away", () => {
  const made = [];

  /** A home for one test, taken away after it with whatever it holds, read-only or not. */
  const aHome = () => {
    const home = mkdtempSync(join(tmpdir(), "clean-home-"));
    made.push(home);
    return home;
  };

  afterEach(() => {
    for (const home of made.splice(0)) {
      execFileSync("chmod", ["-R", "u+rwx", home]);
      rmSync(home, { recursive: true, force: true });
    }
  });

  /**
   * A file the application opened, under `cache`, as the core leaves it: a copy only its owner
   * reads, in a folder of its own that only its owner reads and enters.
   */
  const anOpenedFile = (cache) => {
    const place = join(cache, "Opened", "0123456789abcdef0123456789abcdef");
    mkdirSync(place, { recursive: true });
    writeFileSync(join(place, "brief.pdf"), "a copy");
    chmodSync(join(place, "brief.pdf"), 0o400);
    chmodSync(place, 0o500);
    return place;
  };

  /** A read-only folder that is not this build's, with a file in it. */
  const somebodyElses = (home) => {
    const folder = join(home, "elsewhere");
    mkdirSync(folder);
    writeFileSync(join(folder, "kept"), "kept");
    chmodSync(folder, 0o500);
    return folder;
  };

  const untouched = (folder) => {
    expect(statSync(folder).mode & 0o777).toBe(0o500);
    expect(readFileSync(join(folder, "kept"), "utf8")).toBe("kept");
  };

  const there = (path) => lstatSync(path, { throwIfNoEntry: false }) !== undefined;

  it("takes away the copies of the files it opened, read-only as the core leaves them", () => {
    const home = aHome();
    const system = { cache: join(home, "C"), temp: join(home, "T") };
    const place = anOpenedFile(join(home, "Library", "Caches", NAME));
    mkdirSync(join(home, "Library", "Application Support", NAME), { recursive: true });
    writeFileSync(join(home, "Library", "Application Support", NAME, "profile.sqlite3"), "");
    mkdirSync(join(system.cache, IDENTIFIER), { recursive: true });
    const theRealOnes = anOpenedFile(join(home, "Library", "Caches", real.folder));

    // What stopped a run at its start: a plain removal is refused the copy. Node 26 names the
    // folder left behind instead of the file it was refused.
    expect(() => rmSync(place, { recursive: true, force: true })).toThrow(/EACCES|ENOTEMPTY/);

    takeAwayTheLeftovers(home, system);

    expect(leftovers(home, system).filter(there)).toEqual([]);
    expect(statSync(theRealOnes).mode & 0o777).toBe(0o500);
    expect(existsSync(join(theRealOnes, "brief.pdf"))).toBe(true);
  });

  it("follows no link, inside a place or as the place itself", () => {
    const home = aHome();
    const elsewhere = somebodyElses(home);
    const cache = join(home, "Library", "Caches", NAME);
    const profile = join(home, "Library", "Application Support", NAME);
    mkdirSync(cache, { recursive: true });
    mkdirSync(dirname(profile), { recursive: true });
    symlinkSync(elsewhere, join(cache, "a link"));
    symlinkSync(elsewhere, profile);

    takeAwayTheLeftovers(home, {});

    expect(there(cache)).toBe(false);
    expect(there(profile)).toBe(false);
    untouched(elsewhere);
  });

  it("asks nothing of a home where a run left nothing", () => {
    expect(() => takeAwayTheLeftovers(aHome(), {})).not.toThrow();
  });
});
