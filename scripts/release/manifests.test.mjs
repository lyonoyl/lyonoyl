import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { KINDS, SYSTEMS } from "./installers.mjs";
import { archivesOf, COPIES, manifestOf, newer, notesFrom, writeManifests, writtenOut } from "./manifests.mjs";

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..");

/** A file in the release's folder, by name, with its size and digest. */
const aFile = (contents) => ({ bytes: Buffer.byteLength(contents), sha256: sha256(contents) });

/** The record a build keeps of the files it laid out, and whether it compiled the update key in. */
const aRecord = (files, updates = true) => ({ updates, files: Object.entries(files).map(([name, contents]) => ({ name, bytes: Buffer.byteLength(contents), sha256: sha256(contents) })) });

describe("what each kind of copy takes", () => {
  it("names every file as the build that lays it out names it, by the system and the processor, and never the version", () => {
    expect(["arm64", "x64"].map((processor) => Object.values(COPIES).map((copy) => copy.named(processor)))).toEqual([
      ["lyonoyl-mail-macos-arm64.app.tar.gz", "lyonoyl-mail-windows-arm64.exe.gz", "lyonoyl-mail-linux-arm64.AppImage", "lyonoyl-mail-linux-arm64.deb"],
      ["lyonoyl-mail-macos-x64.app.tar.gz", "lyonoyl-mail-windows-x64.exe.gz", "lyonoyl-mail-linux-x64.AppImage", "lyonoyl-mail-linux-x64.deb"],
    ]);
    expect(COPIES.windows.named("x64")).toBe(SYSTEMS.win32.update("x64"));
    expect(COPIES.appimage.named("x64")).toBe(KINDS.appimage.named("x64"));
    expect(COPIES.deb.named("x64")).toBe(KINDS.deb.named("x64"));
  });

  it("names every kind's folder, the file it takes and the installer beside it as every copy and the release's own check name them", () => {
    const updates = join(root, "src-tauri", "src", "infrastructure", "updates");
    const providers = readFileSync(join(updates, "providers", "mod.rs"), "utf8");
    const check = readFileSync(join(updates, "before_publishing", "mod.rs"), "utf8");
    const folders = Object.fromEntries([...providers.matchAll(/Self::(\w+) => "([a-z]+)"/g)].map((match) => [match[1], match[2]]));
    const table = /static NAMED: \[Naming; \d+\] = \[([\s\S]*?)\n\];/.exec(check)?.[1] ?? "";
    const named = [...table.matchAll(/installation: Installation::(\w+),\s*start: "([^"]+)",\s*end: "([^"]+)",\s*beside: (?:Some\("([^"]+)"\)|None)/g)].map(
      ([, installation, start, end, beside]) => ({ folder: folders[installation], start, end, beside }),
    );
    const installers = { macos: KINDS.dmg.named, windows: KINDS.nsis.named };

    expect(named.map((kind) => kind.folder)).toEqual(Object.keys(COPIES));
    for (const { folder, start, end, beside } of named) {
      for (const processor of ["arm64", "x64"]) {
        expect(`${start}${processor}${end}`).toBe(COPIES[folder].named(processor));
        expect(beside ? `${start}${processor}${beside}` : undefined).toBe(installers[folder]?.(processor));
        expect(COPIES[folder].beside?.(processor)).toBe(folder === "macos" ? undefined : installers[folder]?.(processor));
      }
    }
  });
});

describe("which version is newer", () => {
  it("reads each of the three numbers as a number, and a version as no newer than itself", () => {
    expect(newer("1.10.0", "1.9.9")).toBe(true);
    expect(newer("1.2.1", "1.2.0")).toBe(true);
    expect(newer("2.0.0", "1.99.99")).toBe(true);
    expect(newer("1.2.0", "1.2.0")).toBe(false);
    expect(newer("1.1.9", "1.2.0")).toBe(false);
  });
});

describe("the notes", () => {
  const languages = ["en", "ru"];

  it("takes a text under every catalogue's name, trimmed", () => {
    expect(notesFrom({ en: " What changed \n", ru: "Что изменилось" }, languages)).toEqual({ notes: { en: "What changed", ru: "Что изменилось" } });
  });

  it("refuses what is not one object, a language with no catalogue, a missing note, a note that is not a text, and an empty one", () => {
    for (const written of [null, [], "text", 1]) expect(notesFrom(written, languages).problem).toMatch(/one object/);
    expect(notesFrom({ en: "a", ru: "b", xx: "c" }, languages).problem).toBe("Notes in xx, which the window has no catalogue for.");
    expect(notesFrom({ en: "a" }, languages).problem).toBe("There is no note in ru.");
    expect(notesFrom({ en: "a", ru: 1 }, languages).problem).toBe("The note in ru is not a text.");
    expect(notesFrom({ en: "a", ru: "  \n" }, languages).problem).toBe("The note in ru is empty.");
  });
});

describe("the archives a copy on Windows or Linux is offered", () => {
  const windows = (processor) => SYSTEMS.win32.update(processor);
  const setup = (processor) => KINDS.nsis.named(processor);
  /** What a Windows build for `processor` lays out: its installer, and the program beside it, gzipped. */
  const laidOut = (processor) => ({ [setup(processor)]: `the installer for ${processor}`, [windows(processor)]: `the program for ${processor}` });
  /** The release's folder, holding what the builds laid out. */
  const holding = (...builds) => new Map(builds.flatMap((contents) => Object.entries(contents).map(([name, text]) => [name, aFile(text)])));

  it("names each file of its kind the release holds, by the processor a copy asks with, as its build laid it out", () => {
    const records = new Map([
      ["windows-arm64.json", aRecord(laidOut("arm64"))],
      ["windows-x64.json", aRecord(laidOut("x64"))],
    ]);

    expect(archivesOf("windows", { files: holding(laidOut("arm64"), laidOut("x64")), records })).toEqual({
      archives: {
        aarch64: { file: windows("arm64"), ...aFile("the program for arm64") },
        x86_64: { file: windows("x64"), ...aFile("the program for x64") },
      },
      problems: [],
    });
  });

  it("offers nothing for a processor the release holds no file for, and says nothing about it", () => {
    const records = new Map([["windows-x64.json", aRecord(laidOut("x64"))]]);

    expect(archivesOf("windows", { files: holding(laidOut("x64")), records })).toEqual({
      archives: { x86_64: { file: windows("x64"), ...aFile("the program for x64") } },
      problems: [],
    });
    expect(archivesOf("deb", { files: holding(laidOut("x64")), records })).toEqual({ archives: {}, problems: [] });
  });

  it("reads the AppImage and the package from the one record Linux's build keeps for both", () => {
    const appimage = KINDS.appimage.named("arm64");
    const deb = KINDS.deb.named("arm64");
    const linux = { [appimage]: "an AppImage", [deb]: "a package" };
    const records = new Map([["linux-arm64.json", aRecord(linux)]]);

    expect(archivesOf("appimage", { files: holding(linux), records })).toEqual({ archives: { aarch64: { file: appimage, ...aFile("an AppImage") } }, problems: [] });
    expect(archivesOf("deb", { files: holding(linux), records })).toEqual({ archives: { aarch64: { file: deb, ...aFile("a package") } }, problems: [] });
  });

  it("refuses a file with no record, one its record does not list, one that is not the file its build laid out, and one built without the key, naming the command that makes it again", () => {
    const files = holding(laidOut("arm64"));
    const asked = (records) => archivesOf("windows", { files, records });
    const again = "npm run app:release:windows:arm64 makes it again";

    expect(asked(new Map())).toEqual({ archives: {}, problems: [`${windows("arm64")} has no record of the build that made it, so nobody knows whether it carries the update key: ${again}`] });
    expect(asked(new Map([["windows-arm64.json", aRecord({ [setup("arm64")]: "the installer for arm64" })]])).problems).toHaveLength(1);
    expect(asked(new Map([["windows-arm64.json", aRecord({ ...laidOut("arm64"), [windows("arm64")]: "another program" })]])).problems).toEqual([
      `${windows("arm64")} is not the file its build laid out: ${again}`,
    ]);
    const { updates: _, ...silent } = aRecord(laidOut("arm64"));
    for (const record of [aRecord(laidOut("arm64"), false), silent]) {
      expect(asked(new Map([["windows-arm64.json", record]]))).toEqual({
        archives: {},
        problems: [`${windows("arm64")} was built without the update key, so a copy that took it would never update again: ${again}, with the key the identity file names`],
      });
    }
  });

  it("refuses an update with no installer beside it, an installer with no update, and an installer another build laid out", () => {
    const records = new Map([["windows-arm64.json", aRecord(laidOut("arm64"))]]);
    const again = "npm run app:release:windows:arm64 makes it again, with both";

    expect(archivesOf("windows", { files: holding({ [windows("arm64")]: "the program for arm64" }), records })).toEqual({
      archives: {},
      problems: [`${windows("arm64")} has no ${setup("arm64")} beside it, so nobody could install what it updates: ${again}`],
    });
    expect(archivesOf("windows", { files: holding({ [setup("arm64")]: "the installer for arm64" }), records })).toEqual({
      archives: {},
      problems: [`${setup("arm64")} has no ${windows("arm64")} beside it, so the copies already installed would never be offered this release: ${again}`],
    });
    expect(archivesOf("windows", { files: holding({ ...laidOut("arm64"), [setup("arm64")]: "an installer from another build" }), records })).toEqual({
      archives: {},
      problems: [`${setup("arm64")} is not the installer the build that made ${windows("arm64")} laid out beside it: npm run app:release:windows:arm64 makes it again`],
    });
  });
});

describe("a manifest as it is written", () => {
  it("lists its archives in the order of their processors' names", () => {
    const manifest = manifestOf({ version: "1.2.0", archives: { x86_64: { file: "b" }, aarch64: { file: "a" } }, notes: { en: "n" } });

    expect(Object.keys(manifest.archives)).toEqual(["aarch64", "x86_64"]);
    expect(Object.keys(manifest)).toEqual(["version", "archives", "notes"]);
  });

  it("writes every letter past ASCII as an escape JSON reads back as the letter, and ends with a line", () => {
    const manifest = { version: "1.2.0", archives: {}, notes: { ru: "Исправления", ar: "إصلاحات" } };
    const text = writtenOut(manifest);

    expect(text).toMatch(/^[\x00-\x7f]*$/);
    expect(text).toContain("\\u0418");
    expect(text.endsWith("}\n")).toBe(true);
    expect(JSON.parse(text)).toEqual(manifest);
  });
});

describe("the manifests of a release, written", () => {
  const languages = readdirSync("src/shared/i18n/locales")
    .filter((file) => file.endsWith(".json"))
    .map((file) => file.slice(0, -".json".length));
  const notes = Object.fromEntries(languages.map((language) => [language, `what changed, in ${language}`]));
  let folder;
  let files;
  let logs;
  let into;

  /** What the update script hands over for the Mac's archive of `machine`, and the notes where given. */
  const handed = (machine, { withNotes = true, version = "1.2.0" } = {}) => {
    const label = machine === "aarch64" ? "arm64" : "x64";
    const file = COPIES.macos.named(label);
    writeFileSync(join(files, file), `the archive for ${label}`);
    const notesAt = join(folder, "notes.json");
    writeFileSync(notesAt, JSON.stringify(notes));
    return {
      LYONOYL_VERSION: version,
      LYONOYL_MACHINES: machine,
      LYONOYL_FILE: file,
      LYONOYL_BYTES: String(Buffer.byteLength(`the archive for ${label}`)),
      LYONOYL_SHA256: sha256(`the archive for ${label}`),
      LYONOYL_NOTES: withNotes ? notesAt : "",
      LYONOYL_FILES: files,
      LYONOYL_LOGS: logs,
      LYONOYL_INTO: into,
    };
  };
  /** A build of Windows or Linux that laid its files out, with the record it kept. */
  const built = (system, processor, contents, updates = true) => {
    for (const [name, text] of Object.entries(contents)) writeFileSync(join(files, name), text);
    writeFileSync(join(logs, `${system}-${processor}.json`), JSON.stringify(aRecord(contents, updates)));
  };
  const read = (kind) => JSON.parse(readFileSync(join(into, kind, "latest.json"), "utf8"));

  beforeEach(() => {
    folder = mkdtempSync(join(tmpdir(), "manifests-"));
    files = join(folder, "files");
    logs = join(folder, "logs");
    into = join(folder, "manifest");
    for (const made of [files, logs]) mkdirSync(made);
    vi.spyOn(console, "log").mockImplementation(() => {});
    vi.spyOn(console, "error").mockImplementation(() => {});
  });

  afterEach(() => {
    vi.restoreAllMocks();
    rmSync(folder, { recursive: true, force: true });
  });

  it("writes one for each kind of copy the release carries files for, each with the same version and notes", () => {
    built("windows", "arm64", { [SYSTEMS.win32.update("arm64")]: "a program", "lyonoyl-mail-windows-arm64-setup.exe": "an installer" });
    built("linux", "x64", { [KINDS.appimage.named("x64")]: "an AppImage", [KINDS.deb.named("x64")]: "a package" });

    expect(writeManifests(handed("aarch64"))).toBe(0);

    expect(readdirSync(into).sort()).toEqual(["appimage", "deb", "macos", "windows"]);
    for (const kind of ["macos", "windows", "appimage", "deb"]) {
      expect(read(kind).version).toBe("1.2.0");
      expect(read(kind).notes).toEqual(notes);
    }
    expect(read("macos").archives).toEqual({ aarch64: { file: "lyonoyl-mail-macos-arm64.app.tar.gz", ...aFile("the archive for arm64") } });
    expect(read("windows").archives).toEqual({ aarch64: { file: "lyonoyl-mail-windows-arm64.exe.gz", ...aFile("a program") } });
    expect(read("appimage").archives).toEqual({ x86_64: { file: "lyonoyl-mail-linux-x64.AppImage", ...aFile("an AppImage") } });
    expect(read("deb").archives).toEqual({ x86_64: { file: "lyonoyl-mail-linux-x64.deb", ...aFile("a package") } });
  });

  it("adds the second kind of Mac to the first in the run for the second image, with the notes the first wrote", () => {
    expect(writeManifests(handed("aarch64"))).toBe(0);
    expect(writeManifests(handed("x86_64", { withNotes: false }))).toBe(0);

    expect(Object.keys(read("macos").archives)).toEqual(["aarch64", "x86_64"]);
    expect(read("macos").notes).toEqual(notes);
  });

  it("writes nothing for a kind the release carries no file for, and takes away what an earlier run wrote for it", () => {
    built("windows", "x64", { [SYSTEMS.win32.update("x64")]: "a program", [KINDS.nsis.named("x64")]: "an installer" });
    expect(writeManifests(handed("aarch64"))).toBe(0);
    expect(readdirSync(into).sort()).toEqual(["macos", "windows"]);
    rmSync(join(files, SYSTEMS.win32.update("x64")));
    rmSync(join(files, KINDS.nsis.named("x64")));

    expect(writeManifests(handed("aarch64"))).toBe(0);

    expect(readdirSync(into)).toEqual(["macos"]);
  });

  it("writes nothing at all where a file of Windows or Linux was built without the update key", () => {
    built("windows", "arm64", { [SYSTEMS.win32.update("arm64")]: "a program", [KINDS.nsis.named("arm64")]: "an installer" });
    built("linux", "arm64", { [KINDS.appimage.named("arm64")]: "an AppImage", [KINDS.deb.named("arm64")]: "a package" }, false);

    expect(writeManifests(handed("aarch64"))).toBe(1);

    expect(existsSync(into)).toBe(false);
    expect(console.error).toHaveBeenCalledWith(expect.stringContaining("lyonoyl-mail-linux-arm64.AppImage was built without the update key"));
    expect(console.error).toHaveBeenCalledWith(expect.stringContaining("lyonoyl-mail-linux-arm64.deb was built without the update key"));
  });

  it("refuses a version older than one a manifest already names, and leaves that manifest as it was", () => {
    expect(writeManifests(handed("aarch64", { version: "1.3.0" }))).toBe(0);
    const before = readFileSync(join(into, "macos", "latest.json"), "utf8");

    expect(writeManifests(handed("aarch64", { version: "1.2.0" }))).toBe(1);

    expect(readFileSync(join(into, "macos", "latest.json"), "utf8")).toBe(before);
    expect(console.error).toHaveBeenCalledWith(expect.stringContaining("already names 1.3.0, which is newer than 1.2.0"));
  });

  it("asks for the notes where no manifest names this version yet", () => {
    expect(writeManifests(handed("aarch64", { withNotes: false }))).toBe(1);

    expect(existsSync(into)).toBe(false);
    expect(console.error).toHaveBeenCalledWith(expect.stringContaining("No manifest names 1.2.0 yet, so it needs the notes"));
  });
});
