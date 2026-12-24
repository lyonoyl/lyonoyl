// What the window of a disk image shows when it opens, read off the image itself.
//
//     node scripts/release/image-window.mjs <where the image is attached>
//
// Run by `scripts/release/image-window.sh` on the image a build just made. The bundler's script makes
// the image and has Finder lay out the window it opens in: the picture behind it, and where the
// application and the link to Applications stand. It stops waiting for Finder as soon as Finder has
// written any layout at all, and what Finder has written by then can hold the icons' places without
// the picture, so an image can come out bare while the build says nothing of it.
//
// Finder keeps a folder's layout in the folder's `.DS_Store`: a file of blocks, one of which roots a
// tree of records, each the name of a file, a four-letter code for what the record says, and a
// value. Two kinds of record say what the window shows: `icvp` on the folder itself, named `.`, a
// property list whose `backgroundType` is 2 when a picture is the background and whose
// `backgroundImageAlias` names the picture; and `Iloc` on each icon, where it stands. What the window
// is to show is what `src-tauri/tauri.conf.json` asks the bundler for.
//
// It says what the window shows and exits 0 where that is what was asked for; it says what is
// missing, or why the layout cannot be read, and exits 1 otherwise.

import { existsSync, readFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

/** The configuration the bundler lays the window out from, from the root of the tree. */
export const CONFIGURATION = "src-tauri/tauri.conf.json";

/** The name the bundler gives the link a person drags the application onto. */
const APPLICATIONS = "Applications";

/** What `backgroundType` says in a folder's view options when a picture is the background. */
const A_PICTURE = 2;

/** `offset`, once `length` bytes from it are known to be there; throws where the bytes end first. */
function within(bytes, offset, length, what) {
  if (!Number.isInteger(offset) || !Number.isInteger(length) || offset < 0 || length < 0 || offset + length > bytes.length) {
    throw new Error(`${what} ends before what it describes`);
  }
  return offset;
}

/** Text written in UTF-16 with its high byte first, as Finder and property lists write it. */
const utf16 = (bytes) => Buffer.from(bytes).swap16().toString("utf16le");

/**
 * Every record a `.DS_Store` holds, as `{ name, code, value }`, where the value is a number, a truth
 * value, text, or the bytes of a blob. Throws on bytes that are not such a file.
 */
export function recordsOf(bytes) {
  const what = "the layout file";
  const u32 = (offset) => bytes.readUInt32BE(within(bytes, offset, 4, what));
  const text = (offset, length) => bytes.toString("latin1", within(bytes, offset, length, what), offset + length);
  if (bytes.length < 36 || u32(0) !== 1 || text(4, 4) !== "Bud1") throw new Error("the layout file is not one Finder writes");

  // Every offset after the first four bytes counts from the fifth. The allocator's block says how
  // many blocks the file holds and where each one starts, in slots of 256, then which blocks have
  // names. A block's address keeps its size as a power of two in its lowest five bits, and where it
  // starts in the rest.
  const allocator = u32(8) + 4;
  const blocks = u32(allocator);
  const addresses = [];
  for (let block = 0; block < blocks; block += 1) addresses.push(u32(allocator + 8 + 4 * block));
  let at = allocator + 8 + 4 * 256 * Math.ceil(blocks / 256);
  const names = u32(at);
  at += 4;
  const named = new Map();
  for (let entry = 0; entry < names; entry += 1) {
    const length = bytes[within(bytes, at, 1, what)];
    named.set(text(at + 1, length), u32(at + 1 + length));
    at += 1 + length + 4;
  }
  const start = (block) => {
    if (!Number.isInteger(block) || block >= addresses.length) throw new Error("the layout file names a block it does not hold");
    const address = addresses[block];
    return address - (address & 0x1f) + 4;
  };

  // A record: the file's name in UTF-16, counted in characters, the record's code, the kind of its
  // value, and the value.
  const records = [];
  const recordAt = (from) => {
    const length = 2 * u32(from);
    const name = utf16(bytes.subarray(within(bytes, from + 4, length, what), from + 4 + length));
    const code = text(from + 4 + length, 4);
    const kind = text(from + 8 + length, 4);
    const value = from + 12 + length;
    let size;
    switch (kind) {
      case "bool":
        records.push({ name, code, value: bytes[within(bytes, value, 1, what)] !== 0 });
        size = 1;
        break;
      case "long":
      case "shor":
        records.push({ name, code, value: u32(value) });
        size = 4;
        break;
      case "type":
        records.push({ name, code, value: text(value, 4) });
        size = 4;
        break;
      case "comp":
      case "dutc":
        records.push({ name, code, value: bytes.readBigUInt64BE(within(bytes, value, 8, what)) });
        size = 8;
        break;
      case "blob":
        size = 4 + u32(value);
        records.push({ name, code, value: bytes.subarray(within(bytes, value + 4, size - 4, what), value + size) });
        break;
      case "ustr":
        size = 4 + 2 * u32(value);
        records.push({ name, code, value: utf16(bytes.subarray(within(bytes, value + 4, size - 4, what), value + size)) });
        break;
      default:
        throw new Error(`the layout file holds a value of a kind it does not say how to read: ${kind}`);
    }
    return value + size;
  };

  // The tree's own block names its root and how many levels stand above the leaves. A node starts
  // with the child after its last record, or 0 in a leaf, and how many records it holds; above the
  // leaves each record has the child before it. A tree that comes back to a block it has read, or
  // goes deeper than it says, does not end, and is refused.
  if (!named.has("DSDB")) throw new Error("the layout file holds no records");
  const tree = start(named.get("DSDB"));
  const read = new Set();
  const readNode = (block, levels) => {
    if (levels < 0) throw new Error("the layout file's tree is deeper than it says");
    if (read.has(block)) throw new Error("the layout file's tree comes back to a block it has read");
    read.add(block);
    let from = start(block);
    const last = u32(from);
    const held = u32(from + 4);
    from += 8;
    for (let record = 0; record < held; record += 1) {
      if (last !== 0) {
        readNode(u32(from), levels - 1);
        from += 4;
      }
      from = recordAt(from);
    }
    if (last !== 0) readNode(last, levels - 1);
  };
  readNode(u32(tree), u32(tree + 4));
  return records;
}

/**
 * What a binary property list holds: numbers, truth values, dates as seconds, text, bytes, lists
 * and dictionaries. Every kind of value the format has is read, so a key nobody asks about cannot
 * stop the one somebody does. Throws on bytes that are not such a list.
 */
export function plistOf(bytes) {
  const what = "the view options";
  if (bytes.length < 40 || bytes.toString("latin1", 0, 8) !== "bplist00") throw new Error("the view options are not a property list");
  // Its last 32 bytes say how wide an offset and a reference are, how many objects it holds, which
  // one is at the top, and where the table of their offsets starts.
  const trailer = bytes.length - 32;
  const offsetWidth = bytes[trailer + 6];
  const referenceWidth = bytes[trailer + 7];
  const objects = Number(bytes.readBigUInt64BE(trailer + 8));
  const top = Number(bytes.readBigUInt64BE(trailer + 16));
  const table = Number(bytes.readBigUInt64BE(trailer + 24));
  const unsigned = (at, width) => {
    within(bytes, at, width, what);
    if (width >= 1 && width <= 6) return bytes.readUIntBE(at, width);
    if (width === 8) return Number(bytes.readBigUInt64BE(at));
    throw new Error("the view options hold a number of a width nobody writes");
  };

  // An object starts with a byte whose high half says what it is and whose low half says how long,
  // or 15 where the length follows as a number of its own. An object several others refer to is read
  // once, and one that holds itself, however far down, is refused.
  const seen = new Map();
  const objectAt = (index, depth) => {
    if (!Number.isInteger(index) || index >= objects) throw new Error("the view options refer to what they do not hold");
    if (seen.has(index)) return seen.get(index);
    if (depth > 32) throw new Error("the view options hold themselves");
    const value = valueAt(unsigned(table + index * offsetWidth, offsetWidth), depth);
    seen.set(index, value);
    return value;
  };
  const valueAt = (from, depth) => {
    let at = from;
    const marker = bytes[within(bytes, at, 1, what)];
    const low = marker & 0x0f;
    at += 1;
    const length = () => {
      if (low !== 0x0f) return low;
      const width = 1 << (bytes[within(bytes, at, 1, what)] & 0x0f);
      const counted = unsigned(at + 1, width);
      at += 1 + width;
      return counted;
    };
    const references = (count) => {
      within(bytes, at, count * referenceWidth, what);
      return Array.from({ length: count }, (_, slot) => objectAt(unsigned(at + slot * referenceWidth, referenceWidth), depth + 1));
    };
    switch (marker >> 4) {
      case 0x0:
        if (marker === 0x00 || marker === 0x0f) return null;
        if (marker === 0x08) return false;
        if (marker === 0x09) return true;
        break;
      case 0x1: {
        // Eight bytes are signed; sixteen hold a number past what eight can, the high half first,
        // and Finder writes some of its numbers that way.
        const width = 1 << low;
        if (width <= 4) return unsigned(at, width);
        if (width === 8) return Number(bytes.readBigInt64BE(within(bytes, at, 8, what)));
        if (width === 16) {
          within(bytes, at, 16, what);
          return Number((bytes.readBigUInt64BE(at) << 64n) | bytes.readBigUInt64BE(at + 8));
        }
        break;
      }
      case 0x2:
        if (low === 2) return bytes.readFloatBE(within(bytes, at, 4, what));
        if (low === 3) return bytes.readDoubleBE(within(bytes, at, 8, what));
        break;
      case 0x3:
        if (marker === 0x33) return bytes.readDoubleBE(within(bytes, at, 8, what));
        break;
      case 0x4: {
        const counted = length();
        return bytes.subarray(within(bytes, at, counted, what), at + counted);
      }
      case 0x5: {
        const counted = length();
        return bytes.toString("latin1", within(bytes, at, counted, what), at + counted);
      }
      case 0x6: {
        const counted = 2 * length();
        return utf16(bytes.subarray(within(bytes, at, counted, what), at + counted));
      }
      case 0x8:
        return unsigned(at, low + 1);
      case 0xa:
      case 0xc:
        return references(length());
      case 0xd: {
        const counted = length();
        const both = references(2 * counted);
        const dictionary = Object.create(null);
        for (let slot = 0; slot < counted; slot += 1) dictionary[both[slot]] = both[counted + slot];
        return dictionary;
      }
      default:
        break;
    }
    throw new Error(`the view options hold a value of a kind they do not say how to read: 0x${marker.toString(16)}`);
  };
  return objectAt(top, 0);
}

/**
 * The name of the file a Finder alias points at. The alias starts with 150 bytes that hold, fifty in,
 * the name cut to 31 characters, a byte for its length first; the whole name follows among the
 * tagged parts after them, as part 14, in UTF-16 after a count of its characters. Throws on an alias
 * of a version other than the one Finder writes, 2.
 */
export function namedBy(alias) {
  const what = "the picture's alias";
  if (alias.length < 150 || alias.readUInt16BE(6) !== 2) throw new Error("the picture behind the window is named in a form this does not read");
  for (let at = 150; ; ) {
    within(alias, at, 4, what);
    const tag = alias.readUInt16BE(at);
    const length = alias.readUInt16BE(at + 2);
    if (tag === 0xffff) break;
    within(alias, at + 4, length, what);
    if (tag === 14) {
      const characters = alias.readUInt16BE(within(alias, at + 4, 2, what));
      if (2 + 2 * characters > length) throw new Error(`${what} ends before what it describes`);
      return utf16(alias.subarray(at + 6, at + 6 + 2 * characters));
    }
    at += 4 + length + (length % 2);
  }
  const length = alias[50];
  if (length > 63) throw new Error(`${what} ends before what it describes`);
  return alias.toString("latin1", 51, 51 + length);
}

/** What the window of the image attached at `root` shows: the picture behind it, and where each icon stands. */
export function windowAt(root) {
  const file = join(root, ".DS_Store");
  const places = Object.create(null);
  // An image whose window Finder never laid out holds no layout file at all.
  if (!existsSync(file)) return { background: null, places };
  const records = recordsOf(readFileSync(file));
  for (const record of records) {
    if (record.code === "Iloc" && Buffer.isBuffer(record.value) && record.value.length >= 8) {
      places[record.name] = { x: record.value.readInt32BE(0), y: record.value.readInt32BE(4) };
    }
  }
  const options = records.find((record) => record.name === "." && record.code === "icvp" && Buffer.isBuffer(record.value));
  const viewed = options ? plistOf(options.value) : null;
  const picture = viewed?.backgroundType === A_PICTURE && Buffer.isBuffer(viewed.backgroundImageAlias) ? namedBy(viewed.backgroundImageAlias) : null;
  return { background: picture, places };
}

/** What `tauri.conf.json` asks the window to show: the picture behind it, and where each icon stands. */
export function askedFor(configuration) {
  const asked = configuration?.bundle?.macOS?.dmg ?? {};
  const places = Object.create(null);
  if (asked.appPosition) places[`${configuration.productName}.app`] = asked.appPosition;
  if (asked.applicationFolderPosition) places[APPLICATIONS] = asked.applicationFolderPosition;
  return { background: asked.background ? basename(asked.background) : null, places };
}

/** What the window lacks of what was asked, a sentence each, and nothing where it shows all of it. */
export function whatIsMissing(shown, asked, root) {
  const missing = [];
  if (asked.background) {
    if (!shown.background) {
      missing.push(`It has no picture behind it, and ${asked.background} was asked for.`);
    } else if (shown.background !== asked.background) {
      missing.push(`The picture behind it is ${shown.background}, and ${asked.background} was asked for.`);
    } else if (!existsSync(join(root, ".background", asked.background))) {
      missing.push(`The picture behind it is ${asked.background}, and the image does not hold it.`);
    }
  }
  for (const [name, place] of Object.entries(asked.places)) {
    const stands = shown.places[name];
    if (!stands) {
      missing.push(`${name} has no place in it, and ${place.x}, ${place.y} was asked for.`);
    } else if (stands.x !== place.x || stands.y !== place.y) {
      missing.push(`${name} stands at ${stands.x}, ${stands.y}, and ${place.x}, ${place.y} was asked for.`);
    }
  }
  return missing;
}

/** Whether the window of the image attached at `root` is what `configuration` asks for: 0 where it is, 1 where it is not. */
export function checkWindow(root, configuration) {
  const asked = askedFor(configuration);
  let shown;
  try {
    shown = windowAt(root);
  } catch (error) {
    console.error(`The disk image's window cannot be read: ${error.message}.`);
    return 1;
  }
  const missing = whatIsMissing(shown, asked, root);
  if (missing.length > 0) {
    console.error("The disk image's window is not what tauri.conf.json asks for.");
    for (const sentence of missing) console.error(`  ${sentence}`);
    return 1;
  }
  const said = Object.entries(asked.places).map(([name, place]) => `${name} at ${place.x}, ${place.y}`);
  if (asked.background) said.unshift(`${asked.background} behind it`);
  console.log(`the disk image's window: ${said.join(", ")}`);
  return 0;
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  if (!process.argv[2]) {
    console.error("Name where the disk image is attached.");
    process.exit(2);
  }
  const root = resolve(process.argv[2]);
  process.chdir(resolve(fileURLToPath(new URL("../..", import.meta.url))));
  process.exit(checkWindow(root, JSON.parse(readFileSync(CONFIGURATION, "utf8"))));
}
