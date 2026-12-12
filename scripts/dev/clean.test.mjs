import { readFileSync } from "node:fs";
import { basename, dirname, join, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

import { IDENTIFIER, NAME, leftovers } from "./clean.mjs";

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
