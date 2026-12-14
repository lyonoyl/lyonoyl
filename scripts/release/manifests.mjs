// The manifests of a release: what tells each kind of copy that a version is out, and which file of
// the release it takes.
//
//     node scripts/release/manifests.mjs      started by scripts/release/update.sh, never by hand
//
// A copy asks for the manifest of its own kind—a Mac's bundle, Windows's program, an AppImage, a
// Debian package—at `updates/v1/<kind>/latest.json` on the project's site, and each manifest is
// written to `publish/<version>/manifest/<kind>/`, the folder the site answers that path from. Every
// manifest of a version carries the same version and the same notes, and names the file of its own
// kind for each processor the release carries one for:
//
//     macos      lyonoyl-mail-macos-<processor>.app.tar.gz, which scripts/release/update.sh makes
//     windows    lyonoyl-mail-windows-<processor>.exe.gz, which the Windows build lays out
//     appimage   lyonoyl-mail-linux-<processor>.AppImage
//     deb        lyonoyl-mail-linux-<processor>.deb
//
// A kind the release carries no file for has no manifest in it. A file of Windows or Linux is named
// only where the record its build kept says that build compiled the update key in, and it is the
// file that build laid out: a copy that took one without the key would never update again.
//
// It reads what `scripts/release/update.sh` hands it in its environment: the version, the notes,
// the release's folders, and the Mac's archive this run made. It writes the manifests and seals
// none of them: the update script seals each, with the password it asked for once.

import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { KINDS, recordName, SYSTEMS } from "./installers.mjs";

/** The processors a release is built for, by the name a copy asks with and the name a file carries. */
export const PROCESSORS = { aarch64: "arm64", x86_64: "x64" };

/**
 * Each kind of copy a release has a manifest for, under the name of the folder it is asked for in:
 * the name of the file it takes for a processor, the system whose build made that file, and the
 * installer a person downloads beside it where that is another file. The Mac's archive is made by
 * the release itself, from the disk image it stands beside, and named in its own run.
 */
export const COPIES = {
  macos: { named: (processor) => `lyonoyl-mail-macos-${processor}.app.tar.gz` },
  windows: { named: SYSTEMS.win32.update, system: "windows", beside: KINDS.nsis.named },
  appimage: { named: KINDS.appimage.named, system: "linux" },
  deb: { named: KINDS.deb.named, system: "linux" },
};

/** Whether version `one` is newer than `other`, both three numbers. */
export function newer(one, other) {
  const [a, b] = [one, other].map((version) => version.split(".").map(Number));
  for (let at = 0; at < 3; at += 1) if (a[at] !== b[at]) return a[at] > b[at];
  return false;
}

/**
 * The notes, one text under the name of every catalogue: `written` as the notes file holds them,
 * trimmed, or a problem naming what is wrong with them.
 */
export function notesFrom(written, languages) {
  if (written === null || typeof written !== "object" || Array.isArray(written)) {
    return { problem: "The notes are one object holding a text under each catalogue's name." };
  }
  const strangers = Object.keys(written).filter((language) => !languages.includes(language));
  if (strangers.length > 0) return { problem: `Notes in ${strangers.join(", ")}, which the window has no catalogue for.` };
  const notes = {};
  for (const language of languages) {
    if (!(language in written)) return { problem: `There is no note in ${language}.` };
    if (typeof written[language] !== "string") return { problem: `The note in ${language} is not a text.` };
    const text = written[language].trim();
    if (text === "") return { problem: `The note in ${language} is empty.` };
    notes[language] = text;
  }
  return { notes };
}

/**
 * The archives a kind of copy made on Windows or Linux is offered, by the processor a copy asks
 * with: each file of that kind the release's folder holds, held to the record of the build that
 * laid it out, with the installer beside it from the same build. An installer with no update
 * beside it is refused as well: the copies of its kind already installed would never be offered
 * the release. `files` maps a name in the folder to its size and digest, and `records` a record's
 * name among the logs to the record.
 */
export function archivesOf(kind, { files, records }) {
  const copy = COPIES[kind];
  const archives = {};
  const problems = [];
  for (const [machine, processor] of Object.entries(PROCESSORS)) {
    const name = copy.named(processor);
    const installer = copy.beside?.(processor);
    const file = files.get(name);
    const again = `npm run app:release:${copy.system}:${processor} makes it again`;
    if (!file) {
      if (installer && files.has(installer)) problems.push(`${installer} has no ${name} beside it, so the copies already installed would never be offered this release: ${again}, with both`);
      continue;
    }
    const record = records.get(recordName(copy.system, processor));
    const laid = (named) => record?.files?.find((one) => one.name === named);
    const made = laid(name);
    if (!made) {
      problems.push(`${name} has no record of the build that made it, so nobody knows whether it carries the update key: ${again}`);
    } else if (made.sha256 !== file.sha256) {
      problems.push(`${name} is not the file its build laid out: ${again}`);
    } else if (record.updates !== true) {
      problems.push(`${name} was built without the update key, so a copy that took it would never update again: ${again}, with the key the identity file names`);
    } else if (installer && !files.has(installer)) {
      problems.push(`${name} has no ${installer} beside it, so nobody could install what it updates: ${again}, with both`);
    } else if (installer && laid(installer)?.sha256 !== files.get(installer).sha256) {
      problems.push(`${installer} is not the installer the build that made ${name} laid out beside it: ${again}`);
    } else {
      archives[machine] = { file: name, bytes: file.bytes, sha256: file.sha256 };
    }
  }
  return { archives, problems };
}

/** A manifest, its archives in the order of their processors' names. */
export function manifestOf({ version, archives, notes }) {
  return { version, archives: Object.fromEntries(Object.keys(archives).sort().map((machine) => [machine, archives[machine]])), notes };
}

/** A manifest as it is written: every letter past ASCII as an escape, which JSON reads back as the letter. */
export function writtenOut(manifest) {
  const text = JSON.stringify(manifest, null, 2).replace(/[\u0080-￿]/g, (letter) => `\\u${letter.charCodeAt(0).toString(16).padStart(4, "0")}`);
  return `${text}\n`;
}

/** The files in the release's folder, each by name with its size and digest. */
function filesIn(folder) {
  const files = new Map();
  for (const name of readdirSync(folder)) {
    const path = join(folder, name);
    if (!statSync(path).isFile()) continue;
    const bytes = readFileSync(path);
    files.set(name, { bytes: bytes.length, sha256: createHash("sha256").update(bytes).digest("hex") });
  }
  return files;
}

/** The records the builds kept among the logs, by name. */
function recordsIn(folder) {
  const records = new Map();
  if (!existsSync(folder)) return records;
  for (const name of readdirSync(folder).filter((file) => file.endsWith(".json"))) {
    try {
      records.set(name, JSON.parse(readFileSync(join(folder, name), "utf8")));
    } catch {
      // A record that does not read is no record, and the file it would vouch for is refused.
    }
  }
  return records;
}

/**
 * Writes the manifests of the release `environment` names, as `scripts/release/update.sh` hands it
 * over, and answers 0; or says what stops it and answers 1. Paths are read from the root of the tree.
 */
export function writeManifests(environment) {
  const problems = [];
  const refuse = () => {
    for (const problem of problems) console.error(`\u001b[31m${problem}\u001b[0m`);
    return 1;
  };
  const version = environment.LYONOYL_VERSION;
  const into = environment.LYONOYL_INTO;

  // What each kind's manifest says now, where an earlier run of this release, or of an earlier one,
  // left it: nothing older than it may replace it.
  const was = {};
  for (const kind of Object.keys(COPIES)) {
    const path = join(into, kind, "latest.json");
    was[kind] = existsSync(path) ? JSON.parse(readFileSync(path, "utf8")) : null;
    if (was[kind] !== null && newer(was[kind].version, version)) problems.push(`The manifest for ${kind} already names ${was[kind].version}, which is newer than ${version}.`);
  }
  if (problems.length) return refuse();

  // One note for every catalogue the window has, read from the tree that made this version.
  const languages = readdirSync("src/shared/i18n/locales")
    .filter((file) => file.endsWith(".json"))
    .map((file) => file.slice(0, -".json".length))
    .sort();
  let notes;
  if (environment.LYONOYL_NOTES) {
    let written;
    try {
      written = JSON.parse(readFileSync(environment.LYONOYL_NOTES, "utf8"));
    } catch {
      problems.push(`The notes are not JSON: ${environment.LYONOYL_NOTES}`);
      return refuse();
    }
    const read = notesFrom(written, languages);
    if (read.problem) {
      problems.push(read.problem);
      return refuse();
    }
    notes = read.notes;
  } else {
    notes = Object.values(was).find((manifest) => manifest?.version === version)?.notes;
    if (!notes) {
      problems.push(`No manifest names ${version} yet, so it needs the notes: --notes <notes.json> holding a text under each of ${languages.join(", ")}.`);
      return refuse();
    }
  }

  // The Mac's: the kinds of Mac this run made replace what the manifest said about them, and the
  // others it named for this version stay, which is how a second image adds its kind to the first.
  const archives = { macos: was.macos?.version === version ? { ...was.macos.archives } : {} };
  for (const machine of environment.LYONOYL_MACHINES.split(" ")) {
    archives.macos[machine] = { file: environment.LYONOYL_FILE, bytes: Number(environment.LYONOYL_BYTES), sha256: environment.LYONOYL_SHA256 };
  }

  // Windows's and Linux's, from what their builds laid out beside the Mac's.
  const files = filesIn(environment.LYONOYL_FILES);
  const records = recordsIn(environment.LYONOYL_LOGS);
  for (const kind of ["windows", "appimage", "deb"]) {
    const found = archivesOf(kind, { files, records });
    archives[kind] = found.archives;
    problems.push(...found.problems);
  }
  if (problems.length) return refuse();

  for (const [kind, offered] of Object.entries(archives)) {
    const folder = join(into, kind);
    // A kind this release carries nothing for has no manifest in it, and none an earlier run left.
    if (Object.keys(offered).length === 0) {
      rmSync(folder, { recursive: true, force: true });
      continue;
    }
    mkdirSync(folder, { recursive: true });
    writeFileSync(join(folder, "latest.json"), writtenOut(manifestOf({ version, archives: offered, notes })));
    console.log(`${kind}: for ${Object.keys(offered).sort().join(" and ")}`);
  }
  return 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  process.chdir(resolve(fileURLToPath(new URL("../..", import.meta.url))));
  process.exit(writeManifests(process.env));
}
