// What a release carries of the machine it was built on and of whoever built it there, looked for in
// what the release made.
//
//     node scripts/release/traces.mjs <what was made> [<the sectors of its volume>]
//
// What was made is a disk image's volume, attached, every file under it read, or a file, read
// whole, and read as what it unpacks to where it is gzipped. The sectors are the volume as
// `hdiutil convert -format UDTO` writes it, every block of it: a block a file gave up keeps what it
// held, and the volume's own records hold the names of its files and their extended attributes,
// none of which reading a file shows. Run by `scripts/release/macos.sh` on the disk image before it
// goes to the notary, and by `scripts/release/update.sh` on the archive a Mac takes an update from.
//
// What it looks for, in any letter case, in UTF-8 and in UTF-16 either way round:
// - the home directory, however a file writes a path to it: with either slash, with a doubled
//   backslash, or with colons as an alias does, and with or without anything before it;
// - the account's name, the computer's name, and the name the Mac goes by on the network, alone and
//   as the host name the system gives, each as a word of its own, so that a name inside a longer word
//   is not taken for it, and none of fewer than five letters, which stands as a word somewhere by
//   chance in the tens of megabytes a release reads;
// - the identifiers of the Mac and its disks, the startup volume's, the data volume's, and the
//   hardware's, as text and as the sixteen bytes they are, and its serial number, as a word of its
//   own.
//
// It names each file that holds any of them, which and how many places, and what the sectors hold
// past what the files do, and exits 1; otherwise it says how much it read and exits 0. No value it
// looks for is ever printed.
//
// `scripts/release/installers.mjs` looks for what names a Windows or a Linux machine with what is
// here, in the installers it makes there: `thisMachine` says what that is.

import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync, readlinkSync, statSync } from "node:fs";
import { homedir, hostname, userInfo } from "node:os";
import { basename, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { gunzipSync } from "node:zlib";

/** A letter or a digit, as a byte reads once its case is lowered. */
const LETTER = /[a-z0-9]/;

/**
 * The fewest letters a name is looked for in as a word of its own. Four given letters stand together,
 * in either letter case, about once in every few hundred million bytes, so a name of four would stand
 * by chance in about one check in three of the tens of megabytes a release is read for in three
 * encodings, and a name of five in about one check in some hundreds.
 */
const SHORTEST_NAME = 5;

/** The folders a path names, without the drive it is on. */
const foldersOf = (path) => path.split(/[\\/]+/).filter((folder) => folder !== "" && !/^[A-Za-z]:$/.test(folder));

/**
 * The ways a file writes a path to `home` that every other way contains: its folders joined by a
 * slash, a backslash, a doubled backslash, and a colon, with nothing before them, where it has two
 * folders or more. A home of one folder is looked for as it is written, with either slash or a
 * doubled backslash, and never without its separator: `root` stands in any program, and `:root` in
 * every stylesheet. A home that is no folder at all, as a container can give an account it does not
 * know, is written in no way of its own.
 */
export function homeForms(home) {
  const folders = foldersOf(home);
  if (folders.length === 0) return [];
  if (folders.length < 2) return [...new Set([home, home.replaceAll("\\", "/"), home.replaceAll("\\", "\\\\")])];
  return [folders.join("/"), folders.join("\\"), folders.join("\\\\"), folders.join(":")];
}

/** `text` as a file holds it, in UTF-8 and in UTF-16 with its low byte first and with its high byte first, its case lowered byte by byte. */
function writtenAs(text) {
  const wide = Buffer.from(text, "utf16le");
  return {
    narrow: Buffer.from(text, "utf8").toString("latin1").toLowerCase(),
    lowFirst: wide.toString("latin1").toLowerCase(),
    highFirst: Buffer.from(wide).swap16().toString("latin1").toLowerCase(),
  };
}

/** Where `within`, text or bytes, holds `sought`, each place past the one before it; nowhere where `sought` is empty, which would stand everywhere. */
function placesOf(within, sought) {
  const places = [];
  if (sought.length === 0) return places;
  for (let at = within.indexOf(sought); at >= 0; at = within.indexOf(sought, at + sought.length)) places.push(at);
  return places;
}

/** Whether the character `width` bytes wide at `at` in `text` is a letter or a digit; nothing past either end is. */
function letterAt(text, at, width, highFirst) {
  if (at < 0 || at + width > text.length) return false;
  if (width === 1) return LETTER.test(text[at]);
  const [high, low] = highFirst ? [text[at], text[at + 1]] : [text[at + 1], text[at]];
  return high === "\0" && LETTER.test(low);
}

/** Whether the `length` bytes at `at` in `text` stand as a word of their own: no letter or digit `width` bytes wide just before them or just after. */
function alone(text, at, length, width, highFirst) {
  return !letterAt(text, at - width, width, highFirst) && !letterAt(text, at + length, width, highFirst);
}

/**
 * Where `text` holds `written`, in UTF-8 and in UTF-16 either way round; where `word` is set, only
 * where no letter or digit stands on either side. Text in UTF-16 whose characters share their high
 * byte, as text in Latin letters does, reads one way round from a byte and the other way round from
 * the byte before it: the two are one place in the file, taken once, and a word where either reading
 * makes it one.
 */
function placesHolding(text, written, word) {
  const { narrow, lowFirst, highFirst } = writtenAs(written);
  const places = placesOf(text, narrow).filter((at) => !word || alone(text, at, narrow.length, 1, false));
  const lows = placesOf(text, lowFirst);
  const highs = placesOf(text, highFirst);
  const lowAt = new Set(lows);
  const highAt = new Set(highs);
  for (const at of lows) {
    if (!word || alone(text, at, lowFirst.length, 2, false) || (highAt.has(at - 1) && alone(text, at - 1, highFirst.length, 2, true))) places.push(at);
  }
  for (const at of highs) {
    if (!lowAt.has(at + 1) && (!word || alone(text, at, highFirst.length, 2, true))) places.push(at);
  }
  return places;
}

/**
 * In how many places `bytes` holds each of `traces`, for those it holds at all: `[{ what, times }]`.
 * A trace is what it is, `what`, the texts that write it, `texts`, whether each is a word of its own,
 * `word`, and bytes that are it as they are, `bytes`; a place two of them find is one place. An empty
 * text or bytes are not looked for, nor a word shorter than SHORTEST_NAME.
 */
export function tracesIn(bytes, traces) {
  const text = bytes.toString("latin1").toLowerCase();
  const found = [];
  for (const { what, texts = [], word = false, bytes: exactly = [] } of traces) {
    const places = new Set();
    for (const written of texts) {
      if (!written || (word && written.length < SHORTEST_NAME)) continue;
      for (const at of placesHolding(text, written, word)) places.add(at);
    }
    for (const sought of exactly) for (const at of placesOf(bytes, sought)) places.add(at);
    if (places.size > 0) found.push({ what, times: places.size });
  }
  return found;
}

/** In how many places `bytes` holds the home directory `home`, however a file writes a path to it, in any letter case and in UTF-16 either way round. */
export function timesCarried(bytes, home) {
  return tracesIn(bytes, [{ what: "home", texts: homeForms(home) }]).reduce((sum, { times }) => sum + times, 0);
}

/** What a command printed, or nothing where it cannot be run or fails. */
function printed(command, args) {
  const ran = spawnSync(command, args, { encoding: "utf8" });
  return ran.status === 0 ? ran.stdout : "";
}

/** An identifier as text and as the sixteen bytes it is, or nothing where it is not one. */
function identifier(what, uuid) {
  const digits = (uuid ?? "").replaceAll("-", "");
  return /^[0-9A-Fa-f]{32}$/.test(digits) ? { what, texts: [uuid], bytes: [Buffer.from(digits, "hex")] } : { what };
}

/**
 * What names this Mac and whoever built on it, as `tracesIn` looks for it: what the system says when
 * asked, through `run`, which gives what a command printed, and the host name it gives, `host`, which
 * is the Mac's name on the network with `.local` after it where nothing else is set. A question the
 * system cannot answer leaves that trace without a text, and it is not looked for.
 */
export function thisMac({ run = printed, home = homedir(), account = userInfo().username, host = hostname() } = {}) {
  const volume = (where) => /<key>VolumeUUID<\/key>\s*<string>([^<]*)<\/string>/.exec(run("diskutil", ["info", "-plist", where]))?.[1];
  const platform = run("ioreg", ["-rd1", "-c", "IOPlatformExpertDevice"]);
  const said = (key) => new RegExp(`"${key}" = "([^"]*)"`).exec(platform)?.[1];
  const name = (key) => run("scutil", ["--get", key]).trim();
  return [
    { what: "the home directory", texts: homeForms(home) },
    { what: "the account's name", texts: [account], word: true },
    { what: "the computer's name", texts: [name("ComputerName")], word: true },
    { what: "the Mac's name on the network", texts: [name("LocalHostName"), host], word: true },
    identifier("the startup volume's identifier", volume("/")),
    identifier("the data volume's identifier", volume("/System/Volumes/Data")),
    identifier("the Mac's hardware identifier", said("IOPlatformUUID")),
    { what: "the Mac's serial number", texts: [said("IOPlatformSerialNumber")], word: true },
  ];
}

/** The account's name, or nothing where the system knows none, as in a container run under a number alone. */
function accountName() {
  try {
    return userInfo().username;
  } catch {
    return "";
  }
}

/**
 * What names a Windows or a Linux machine and whoever built on it, as `tracesIn` looks for it: the
 * home directory, and the account's and the computer's names, the computer's also without the network
 * it is in.
 *
 * An installer there carries other people's work, their licenses, libraries, and icons, which holds
 * people's first names, and words such as owner and desktop, by the hundred. So a name of letters
 * alone is looked for only inside the home directory's path, and one with anything else in it, as the
 * names Windows and Docker give a machine have, alone as well. And a home of one folder, as root's is
 * on every Linux, names nobody and stands in the system's own libraries, so it is not looked for.
 */
export function thisMachine({ home = homedir(), account = accountName(), host = hostname() } = {}) {
  const alone = (...names) => names.filter((name) => /[^\p{L}]/u.test(name));
  return [
    { what: "the home directory", texts: foldersOf(home).length > 1 ? homeForms(home) : [] },
    { what: "the account's name", texts: alone(account), word: true },
    { what: "the computer's name", texts: alone(host, host.split(".")[0]), word: true },
  ];
}

/** Every file under `root`, by its path from there, with what it holds; what a link holds is where it points. */
export function* filesUnder(root, from = "") {
  for (const entry of readdirSync(join(root, from), { withFileTypes: true })) {
    const path = from ? `${from}/${entry.name}` : entry.name;
    if (entry.isDirectory()) yield* filesUnder(root, path);
    else if (entry.isSymbolicLink()) yield { path, bytes: Buffer.from(readlinkSync(join(root, path))) };
    else if (entry.isFile()) yield { path, bytes: readFileSync(join(root, path)) };
  }
}

/** `found` as a sentence says it. */
function said(found) {
  return found.map(({ what, times }) => `${what} ${times === 1 ? "in one place" : `in ${times} places`}`).join(", ");
}

/** What `files` hold of `traces`: how many files were read, in how many places they hold each, and a sentence for each file that holds any. */
export function heldIn(files, traces) {
  const sentences = [];
  const total = new Map();
  let read = 0;
  for (const { path, bytes } of files) {
    read += 1;
    const held = tracesIn(bytes, traces);
    for (const { what, times } of held) total.set(what, (total.get(what) ?? 0) + times);
    if (held.length > 0) sentences.push(`${path} holds ${said(held)}`);
  }
  return { read, total, sentences };
}

/**
 * Whether what was made at `made`, and the sectors of its volume at `sectors` where there are any,
 * name nothing of `traces`: 0 where they do not, 1 where they do, with which and where.
 */
export function checkTraces(made, sectors, traces) {
  const files = statSync(made).isDirectory()
    ? filesUnder(made)
    : [{ path: basename(made), bytes: made.endsWith(".gz") ? gunzipSync(readFileSync(made)) : readFileSync(made) }];
  const { read, total, sentences } = heldIn(files, traces);
  const found = sentences.map((sentence) => `${sentence}.`);
  if (sectors) {
    const past = tracesIn(readFileSync(sectors), traces)
      .map(({ what, times }) => ({ what, times: times - (total.get(what) ?? 0) }))
      .filter(({ times }) => times > 0);
    if (past.length > 0) found.push(`The volume's sectors hold ${said(past)} past what its files hold.`);
  }
  if (found.length > 0) {
    console.error("What the release made names the Mac it was built on, or whoever built it there.");
    for (const sentence of found) console.error(`  ${sentence}`);
    return 1;
  }
  const where = sectors ? `${read} files and every sector of their volume` : read === 1 ? basename(made) : `${read} files`;
  console.log(`nothing in ${where} names this Mac or whoever built on it`);
  return 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const [made, sectors] = process.argv.slice(2);
  if (!made) {
    console.error("Name what the release made: an attached disk image, or a file.");
    process.exit(2);
  }
  process.exit(checkTraces(resolve(made), sectors && resolve(sectors), thisMac()));
}
