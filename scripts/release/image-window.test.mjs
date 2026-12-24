import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { afterEach, describe, expect, it } from "vitest";

import { aliasOnTheVolume, askedFor, CONFIGURATION, layoutAgain, layoutFileOf, namedBy, plistOf, recordsOf, whatIsMissing, windowAt } from "./image-window.mjs";

const PROGRESS = resolve("scripts/lib/progress.sh");
const IMAGE_WINDOW = resolve("scripts/release/image-window.sh");
const READER = resolve("scripts/release/image-window.mjs");
const CONFIG = JSON.parse(readFileSync(CONFIGURATION, "utf8"));
const ASKED = askedFor(CONFIG);
const APP = `${CONFIG.productName}.app`;
const LINK = "Applications";

const folders = [];
afterEach(() => {
  while (folders.length) rmSync(folders.pop(), { recursive: true, force: true });
});

function folder() {
  const made = mkdtempSync(join(tmpdir(), "image-window-"));
  folders.push(made);
  return made;
}

const u32 = (value) => {
  const bytes = Buffer.alloc(4);
  bytes.writeUInt32BE(value);
  return bytes;
};
const utf16 = (text) => Buffer.from(text, "utf16le").swap16();

/** A property list's last 32 bytes: how wide an offset and a reference are, how many objects, and where their offsets are. */
function trailer(offsetWidth, referenceWidth, objects, table) {
  const bytes = Buffer.alloc(32);
  bytes[6] = offsetWidth;
  bytes[7] = referenceWidth;
  bytes.writeBigUInt64BE(BigInt(objects), 8);
  bytes.writeBigUInt64BE(BigInt(table), 24);
  return bytes;
}

const REAL = Symbol("real");
const WIDE = Symbol("wide");
/** A number kept as a real one, as Finder keeps sizes and colors. */
const real = (value) => ({ [REAL]: value });
/** A number kept in sixteen bytes, as Finder keeps the version of its view options. */
const wide = (value) => ({ [WIDE]: value });

/** A binary property list holding `top`, its objects in the order they are met. */
function plist(top) {
  const objects = [];
  const integer = (value) => {
    const width = value < 0x100 ? 1 : value < 0x10000 ? 2 : 4;
    const bytes = Buffer.alloc(1 + width);
    bytes[0] = 0x10 | Math.log2(width);
    bytes.writeUIntBE(value, 1, width);
    return bytes;
  };
  const sized = (marker, count) => (count < 15 ? Buffer.from([marker | count]) : Buffer.concat([Buffer.from([marker | 0x0f]), integer(count)]));
  const encode = (value) => {
    const index = objects.push(null) - 1;
    if (typeof value === "boolean") objects[index] = Buffer.from([value ? 0x09 : 0x08]);
    else if (typeof value === "number") objects[index] = integer(value);
    else if (typeof value === "string") objects[index] = Buffer.concat([sized(0x50, value.length), Buffer.from(value, "latin1")]);
    else if (Buffer.isBuffer(value)) objects[index] = Buffer.concat([sized(0x40, value.length), value]);
    else if (REAL in value) {
      objects[index] = Buffer.alloc(9);
      objects[index][0] = 0x23;
      objects[index].writeDoubleBE(value[REAL], 1);
    } else if (WIDE in value) {
      objects[index] = Buffer.alloc(17);
      objects[index][0] = 0x14;
      objects[index].writeBigUInt64BE(BigInt(value[WIDE]), 9);
    } else {
      const keys = Object.keys(value);
      const references = [...keys.map(encode), ...keys.map((key) => encode(value[key]))];
      objects[index] = Buffer.concat([sized(0xd0, keys.length), Buffer.from(references)]);
    }
    return index;
  };
  encode(top);
  let at = 8;
  const table = Buffer.alloc(2 * objects.length);
  objects.forEach((bytes, index) => {
    table.writeUInt16BE(at, 2 * index);
    at += bytes.length;
  });
  return Buffer.concat([Buffer.from("bplist00", "latin1"), ...objects, table, trailer(2, 1, objects.length, at)]);
}

/** A tagged part of an alias: its tag, its length, and its bytes, padded to an even count. */
function part(tag, body) {
  const head = Buffer.alloc(4);
  head.writeUInt16BE(tag, 0);
  head.writeUInt16BE(body.length, 2);
  return Buffer.concat([head, body, Buffer.alloc(body.length % 2)]);
}

/** The tags of an alias's parts, in the order they stand. */
function tagsOf(bytes) {
  const tags = [];
  for (let at = 150; bytes.readUInt16BE(at) !== 0xffff; at += 4 + bytes.readUInt16BE(at + 2) + (bytes.readUInt16BE(at + 2) % 2)) tags.push(bytes.readUInt16BE(at));
  return tags;
}

/**
 * A Finder alias naming `name`: the 150 bytes before its tagged parts, with the name cut to 31
 * characters fifty in, then the whole name as part 14 unless `whole` is false, then `parts`.
 */
function alias(name, { whole = true, version = 2, parts = [] } = {}) {
  const fixed = Buffer.alloc(150);
  fixed.writeUInt16BE(version, 6);
  const cut = name.slice(0, 31);
  fixed[50] = cut.length;
  fixed.write(cut, 51, "latin1");
  const named = Buffer.concat([Buffer.alloc(2), utf16(name)]);
  named.writeUInt16BE(name.length, 0);
  const bytes = Buffer.concat([fixed, ...(whole ? [part(14, named)] : []), ...parts, Buffer.from("ffff0000", "hex")]);
  bytes.writeUInt16BE(bytes.length, 4);
  return bytes;
}

/** The view options Finder writes for a window with `picture` behind it, or a color where it is null. */
function viewOptions(picture, { type = picture ? 2 : 0, named = picture, parts = [] } = {}) {
  return plist({
    backgroundColorBlue: real(1),
    ...(named ? { backgroundImageAlias: alias(named, { parts }) } : {}),
    showIconPreview: true,
    textSize: real(12),
    backgroundType: type,
    gridOffsetX: real(0),
    viewOptionsVersion: wide(1),
    arrangeBy: "none",
    iconSize: real(picture ? 128 : 48),
    gridSpacing: real(100),
  });
}

/** A record of a layout file: the file it is about, its code, the kind of its value, and the value as written. */
const record = (name, code, kind, value) => Buffer.concat([u32(name.length), utf16(name), Buffer.from(code + kind, "latin1"), value]);
const blob = (name, code, bytes) => record(name, code, "blob", Buffer.concat([u32(bytes.length), bytes]));
/** Where Finder stands an icon: across, then down, then eight bytes it keeps for itself. */
function place(name, { x, y }) {
  const bytes = Buffer.from("0000000000000000ffffffffffff0000", "hex");
  bytes.writeInt32BE(x, 0);
  bytes.writeInt32BE(y, 4);
  return blob(name, "Iloc", bytes);
}

/** The records of a window laid out as tauri.conf.json asks, with `options` for its view options. */
function laidOut({ options = viewOptions(ASKED.background), app = ASKED.places[APP], link = ASKED.places[LINK] } = {}) {
  return [
    blob(".", "icvp", options),
    record(".", "vSrn", "long", u32(1)),
    ...(link ? [place(LINK, link)] : []),
    ...(app ? [place(APP, app)] : []),
  ];
}

/**
 * A `.DS_Store` holding `records`: a header, the allocator's block, the tree's own block, and the
 * tree. `split` stands the middle record in a root above two leaves; `loop` is a root that names
 * itself as its child; `levels` overrides how deep the tree says it is.
 */
function layoutFile(records, { split = false, loop = false, levels, directory = "DSDB" } = {}) {
  const node = (last, entries) => Buffer.concat([u32(last), u32(entries.length), ...entries]);
  const middle = Math.floor(records.length / 2);
  let nodes = [node(0, records)];
  if (split) nodes = [node(4, [Buffer.concat([u32(3), records[middle]])]), node(0, records.slice(0, middle)), node(0, records.slice(middle + 1))];
  if (loop) nodes = [node(2, [])];
  // Block 0 is the allocator's, 1 the tree's own, and the nodes follow, each at an offset that is a
  // multiple of its size.
  const nodeAt = (index) => 0x1000 * (index + 1);
  const addresses = [0x800 | 11, 0x20 | 5, ...nodes.map((_, index) => nodeAt(index) | 12)];
  const allocator = Buffer.concat([
    u32(addresses.length),
    u32(0),
    ...addresses.map(u32),
    Buffer.alloc(4 * (256 - addresses.length)),
    u32(1),
    Buffer.from([directory.length]),
    Buffer.from(directory, "latin1"),
    u32(1),
    Buffer.alloc(4 * 32),
  ]);
  const tree = Buffer.concat([u32(2), u32(levels ?? (split ? 1 : loop ? 5 : 0)), u32(records.length), u32(nodes.length), u32(0x1000)]);
  const file = Buffer.alloc(4 + nodeAt(nodes.length));
  file.writeUInt32BE(1, 0);
  file.write("Bud1", 4, "latin1");
  file.writeUInt32BE(0x800, 8);
  file.writeUInt32BE(2048, 12);
  file.writeUInt32BE(0x800, 16);
  allocator.copy(file, 4 + 0x800);
  tree.copy(file, 4 + 0x20);
  nodes.forEach((bytes, index) => bytes.copy(file, 4 + nodeAt(index)));
  return file;
}

// What Finder writes of the Mac it lays a window out on, as the bundler's image holds it: an alias of
// the temporary image inside the picture's alias, with its path under the home directory of
// whoever built it, a part naming a file server's user, a bookmark of the picture beside the alias,
// and a record of where a file put in the trash came from.
const BUILDER = "zeta";
const ON_THE_IMAGE = [
  part(0, Buffer.from("\x0b.background", "latin1")),
  part(18, Buffer.from(`/.background/${ASKED.background}`, "latin1")),
  part(19, Buffer.from("/Volumes/dmg.000000", "latin1")),
];
const OF_THE_MAC = [
  part(20, Buffer.from(`:Users:${BUILDER}:work:rw.0.dmg Users/${BUILDER}/work/rw.0.dmg`, "latin1")),
  part(21, Buffer.from([0, 12])),
  part(5, Buffer.from(BUILDER, "latin1")),
];

/** The records of a window as Finder leaves it on the bundler's image, `options` for its view options. */
function asFinderLeavesIt({ options = viewOptions(ASKED.background, { parts: [...ON_THE_IMAGE, ...OF_THE_MAC] }) } = {}) {
  const trash = `Users/${BUILDER}/.Trash`;
  return [
    blob(".", "bwsp", plist({ ShowToolbar: false, WindowBounds: "{{100, 100}, {660, 400}}" })),
    blob(".", "icvp", options),
    blob(".", "pBB0", Buffer.from(`the rest of the bookmark, ${BUILDER}'s disk 00000000-0000-4000-8000-000000000002`, "latin1")),
    blob(".", "pBBk", Buffer.from(`book Users ${BUILDER} work rw.0.dmg ${BUILDER} 501`, "latin1")),
    record(".", "vSrn", "long", u32(1)),
    place(".background", { x: 10, y: 10 }),
    place(LINK, ASKED.places[LINK]),
    place(APP, ASKED.places[APP]),
    record(APP, "ptbL", "ustr", Buffer.concat([u32(trash.length), utf16(trash)])),
  ];
}

/** Every block a layout file's allocator lists, the ones it gave out and the ones it holds free, with the header's own. */
function blocksOf(file) {
  const u32At = (offset) => file.readUInt32BE(offset);
  const allocator = u32At(8) + 4;
  const count = u32At(allocator);
  const given = Array.from({ length: count }, (_, index) => u32At(allocator + 8 + 4 * index)).map((address) => ({ at: address & ~0x1f, size: 2 ** (address & 0x1f) }));
  // Past the addresses, the directory: how many names, then each as a length, its letters, and its block.
  let at = allocator + 8 + 4 * 256;
  const names = u32At(at);
  at += 4;
  for (let name = 0; name < names; name += 1) at += 1 + file[at] + 4;
  const free = [];
  for (let power = 0; power < 32; power += 1) {
    const listed = u32At(at);
    at += 4;
    for (let index = 0; index < listed; index += 1) free.push({ at: u32At(at + 4 * index), size: 2 ** power });
    at += 4 * listed;
  }
  return [{ at: 0, size: 32 }, ...given, ...free].sort((a, b) => a.at - b.at);
}

/** Whether `bytes` hold `word` in any letter case, in one byte a letter or in UTF-16 either way round. */
function holds(bytes, word) {
  const text = bytes.toString("latin1").toLowerCase();
  return [Buffer.from(word, "latin1"), Buffer.from(word, "utf16le"), Buffer.from(word, "utf16le").swap16()].some((form) => text.includes(form.toString("latin1").toLowerCase()));
}

/** `object` without `key`. */
const without = (object, key) => Object.fromEntries(Object.entries(object).filter(([name]) => name !== key));

/** An image's volume as the bundler leaves it: the picture in `.background`, and `layout` as Finder's layout of the window. */
function volume({ layout = layoutFile(laidOut()), picture = ASKED.background } = {}) {
  const root = folder();
  if (picture) {
    mkdirSync(join(root, ".background"));
    writeFileSync(join(root, ".background", picture), "a picture");
  }
  if (layout) writeFileSync(join(root, ".DS_Store"), layout);
  return root;
}

/** What a window laid out as `volume` takes it is missing of what tauri.conf.json asks for. */
function missing(laid) {
  const root = volume(laid);
  return whatIsMissing(windowAt(root), ASKED, root);
}

describe("what tauri.conf.json asks of the window", () => {
  it("asks for the picture it names and a place for the application and for the link to Applications", () => {
    const configuration = {
      productName: "Zeta",
      bundle: { macOS: { dmg: { background: "images/behind.tiff", appPosition: { x: 1, y: 2 }, applicationFolderPosition: { x: 3, y: 4 } } } },
    };

    expect(askedFor(configuration)).toEqual({ background: "behind.tiff", places: { "Zeta.app": { x: 1, y: 2 }, Applications: { x: 3, y: 4 } } });
  });

  it("asks this tree's window for a picture and both places, without which the check would pass on anything", () => {
    expect([Boolean(ASKED.background), Object.keys(ASKED.places)]).toEqual([true, [APP, LINK]]);
  });
});

describe("reading a disk image's window", () => {
  it("reads the picture behind the window and where each icon stands", () => {
    expect(windowAt(volume())).toEqual({ background: ASKED.background, places: { [LINK]: ASKED.places[LINK], [APP]: ASKED.places[APP] } });
  });

  it("finds nothing missing from a window laid out as asked", () => {
    expect(missing()).toEqual([]);
  });

  it("finds the picture missing from a window Finder left with a color behind its icons", () => {
    expect(missing({ layout: layoutFile(laidOut({ options: viewOptions(null) })) })).toEqual([
      `It has no picture behind it, and ${ASKED.background} was asked for.`,
    ]);
  });

  it("takes a color behind the window for no picture, whatever picture the options still name", () => {
    expect(missing({ layout: layoutFile(laidOut({ options: viewOptions(ASKED.background, { type: 0 }) })) })).toEqual([
      `It has no picture behind it, and ${ASKED.background} was asked for.`,
    ]);
  });

  it("finds no picture where the options say a picture and name none", () => {
    expect(missing({ layout: layoutFile(laidOut({ options: viewOptions(ASKED.background, { named: null }) })) })).toEqual([
      `It has no picture behind it, and ${ASKED.background} was asked for.`,
    ]);
  });

  it("names the picture the window shows when it is not the one asked for", () => {
    expect(missing({ layout: layoutFile(laidOut({ options: viewOptions("another.tiff") })) })).toEqual([
      `The picture behind it is another.tiff, and ${ASKED.background} was asked for.`,
    ]);
  });

  it("finds the picture missing when the image does not hold the file the window names", () => {
    expect(missing({ picture: null })).toEqual([`The picture behind it is ${ASKED.background}, and the image does not hold it.`]);
  });

  it("names an icon that stands one point from where it was asked to", () => {
    const asked = ASKED.places[APP];

    expect(missing({ layout: layoutFile(laidOut({ app: { x: asked.x + 1, y: asked.y } })) })).toEqual([
      `${APP} stands at ${asked.x + 1}, ${asked.y}, and ${asked.x}, ${asked.y} was asked for.`,
    ]);
  });

  it("names an icon the layout gives no place", () => {
    const asked = ASKED.places[LINK];

    expect(missing({ layout: layoutFile(laidOut({ link: null })) })).toEqual([`${LINK} has no place in it, and ${asked.x}, ${asked.y} was asked for.`]);
  });

  it("finds everything missing from an image whose window Finder never laid out", () => {
    expect(missing({ layout: null })).toHaveLength(3);
  });

  it("reads a tree whose records stand in a root and two leaves below it", () => {
    const root = volume({ layout: layoutFile(laidOut(), { split: true }) });

    expect(windowAt(root)).toEqual({ background: ASKED.background, places: { [LINK]: ASKED.places[LINK], [APP]: ASKED.places[APP] } });
  });

  it("reads a number Finder writes in sixteen bytes, beside the ones it is asked for", () => {
    expect(plistOf(plist({ viewOptionsVersion: wide(1), backgroundType: 2 }))).toEqual({ viewOptionsVersion: 1, backgroundType: 2 });
  });

  it("takes the picture's whole name from the alias when it is longer than the 31 characters kept fifty bytes in", () => {
    const name = "a picture whose name runs past thirty-one characters.tiff";

    expect(namedBy(alias(name))).toBe(name);
  });

  it("takes the picture's name from the bytes fifty in when the alias holds no whole name", () => {
    expect(namedBy(alias("behind.tiff", { whole: false }))).toBe("behind.tiff");
  });

  it("refuses an alias of a version Finder does not write", () => {
    expect(() => namedBy(alias("behind.tiff", { version: 3 }))).toThrow("named in a form this does not read");
  });
});

describe("refusing a layout that cannot be read", () => {
  it("refuses a file that is not a layout Finder writes", () => {
    expect(() => recordsOf(Buffer.from("a file that only holds these words, and nothing Finder wrote"))).toThrow("not one Finder writes");
  });

  it("refuses a layout cut short inside a record, rather than reading past its end", () => {
    expect(() => recordsOf(layoutFile(laidOut()).subarray(0, 4 + 0x1000 + 40))).toThrow("ends before what it describes");
  });

  it("refuses a tree that comes back to a block it has read", () => {
    expect(() => recordsOf(layoutFile([], { loop: true }))).toThrow("comes back to a block it has read");
  });

  it("refuses a tree deeper than it says", () => {
    expect(() => recordsOf(layoutFile(laidOut(), { split: true, levels: 0 }))).toThrow("deeper than it says");
  });

  it("refuses a layout whose tree has no name it knows", () => {
    expect(() => recordsOf(layoutFile(laidOut(), { directory: "XXXX" }))).toThrow("holds no records");
  });

  it("refuses a record whose value is of a kind it does not know", () => {
    expect(() => recordsOf(layoutFile([record(".", "abcd", "what", u32(0))]))).toThrow("does not say how to read: what");
  });

  it("refuses view options that hold themselves", () => {
    // One dictionary, whose one key, "a", has the dictionary itself as its value.
    const looped = Buffer.concat([Buffer.from("bplist00", "latin1"), Buffer.from([0xd1, 0x01, 0x00, 0x51, 0x61]), Buffer.from([8, 11]), trailer(1, 1, 2, 13)]);

    expect(() => plistOf(looped)).toThrow("hold themselves");
  });

  it("refuses a kind of value property lists do not have", () => {
    const unknown = Buffer.concat([Buffer.from("bplist00", "latin1"), Buffer.from([0x70]), Buffer.from([8]), trailer(1, 1, 1, 9)]);

    expect(() => plistOf(unknown)).toThrow("0x70");
  });
});

describe("the layout written again", () => {
  it("keeps the records that make the window, in the order they stood, and no other", () => {
    const written = recordsOf(layoutAgain(layoutFile(asFinderLeavesIt())));

    expect(written.map(({ name, code }) => `${name}:${code}`)).toEqual([".:bwsp", ".:icvp", ".:vSrn", ".background:Iloc", `${LINK}:Iloc`, `${APP}:Iloc`]);
  });

  it("keeps the parts of the picture's alias that find it on the image, in their order, and says its new length", () => {
    const options = plistOf(recordsOf(layoutAgain(layoutFile(asFinderLeavesIt()))).find(({ code }) => code === "icvp").value);
    const kept = options.backgroundImageAlias;

    expect([tagsOf(kept), kept.readUInt16BE(4), kept.length, namedBy(kept)]).toEqual([[14, 0, 18, 19], kept.length, kept.length, ASKED.background]);
  });

  it("leaves nothing of what it drops anywhere in the file", () => {
    const before = layoutFile(asFinderLeavesIt());

    expect([holds(before, BUILDER), holds(layoutAgain(before), BUILDER)]).toEqual([true, false]);
  });

  it("keeps every other value of the view options as Finder wrote it, the number kept in sixteen bytes among them", () => {
    const before = plistOf(viewOptions(ASKED.background, { parts: [...ON_THE_IMAGE, ...OF_THE_MAC] }));
    const icvp = recordsOf(layoutAgain(layoutFile(asFinderLeavesIt()))).find(({ code }) => code === "icvp").value;

    expect([without(plistOf(icvp), "backgroundImageAlias"), icvp.includes(Buffer.from([0x14]))]).toEqual([without(before, "backgroundImageAlias"), true]);
  });

  it("is read back as the window Finder laid out", () => {
    const root = volume({ layout: layoutAgain(layoutFile(asFinderLeavesIt())) });

    expect([windowAt(root), whatIsMissing(windowAt(root), ASKED, root)]).toEqual([
      { background: ASKED.background, places: { ".background": { x: 10, y: 10 }, [LINK]: ASKED.places[LINK], [APP]: ASKED.places[APP] } },
      [],
    ]);
  });

  it("writes the view options of a window with no picture as they were", () => {
    const options = viewOptions(null);

    expect(recordsOf(layoutAgain(layoutFile(laidOut({ options })))).find(({ code }) => code === "icvp").value).toEqual(options);
  });

  it("writes again what it wrote, byte for byte", () => {
    const once = layoutAgain(layoutFile(asFinderLeavesIt()));

    expect(layoutAgain(once).equals(once)).toBe(true);
  });

  it("reads a tree of a root and two leaves, and writes one leaf", () => {
    const written = layoutAgain(layoutFile(asFinderLeavesIt(), { split: true }));

    expect([recordsOf(written).length, written.length]).toEqual([6, 4 + 0x2000]);
  });

  it("lists every stretch of the file as given out or free, once, each where its size puts it", () => {
    const blocks = blocksOf(layoutFileOf(recordsOf(layoutFile(laidOut()))));
    const gaps = blocks.map((block, index) => block.at - (index === 0 ? 0 : blocks[index - 1].at + blocks[index - 1].size));
    const last = blocks.at(-1);

    expect([[...new Set(gaps)], last.at + last.size, blocks.every((block) => block.at % block.size === 0)]).toEqual([[0], 2 ** 31, true]);
  });

  it("refuses records that do not fit one page", () => {
    const many = Array.from({ length: 120 }, (_, index) => ({ name: `icon ${index}`, code: "Iloc", kind: "blob", value: Buffer.alloc(16) }));

    expect(() => layoutFileOf(many)).toThrow("do not fit one page");
  });

  it("refuses an alias of a version it does not write again", () => {
    expect(() => aliasOnTheVolume(alias(ASKED.background, { version: 3 }))).toThrow("named in a form this does not read");
  });

  it("refuses an alias cut short inside one of its parts", () => {
    const whole = alias(ASKED.background, { parts: ON_THE_IMAGE });

    expect(() => aliasOnTheVolume(whole.subarray(0, whole.length - 12))).toThrow("ends before what it describes");
  });

  it("refuses view options that name the picture as something other than an alias", () => {
    const options = plist({ backgroundType: 2, backgroundImageAlias: `/Users/${BUILDER}/picture.tiff` });

    expect(() => layoutAgain(layoutFile(laidOut({ options })))).toThrow("name the picture in a form this does not write again");
  });
});

describe("the reader run on an attached image", () => {
  const run = (...words) => spawnSync(process.execPath, [READER, ...words], { encoding: "utf8", cwd: tmpdir() });

  it("says what the window shows and exits 0 on an image laid out as asked", () => {
    const answer = run(volume());
    const asked = (name) => `${name} at ${ASKED.places[name].x}, ${ASKED.places[name].y}`;

    expect([answer.status, answer.stdout.trim()]).toEqual([0, `the disk image's window: ${ASKED.background} behind it, ${asked(APP)}, ${asked(LINK)}`]);
  });

  it("says what is missing and exits 1 on an image without its picture", () => {
    const answer = run(volume({ layout: layoutFile(laidOut({ options: viewOptions(null) })) }));

    expect([answer.status, answer.stderr.trim()]).toEqual([
      1,
      `The disk image's window is not what tauri.conf.json asks for.\n  It has no picture behind it, and ${ASKED.background} was asked for.`,
    ]);
  });

  it("says why and exits 1 on a layout it cannot read", () => {
    const answer = run(volume({ layout: Buffer.from("a file that only holds these words, and nothing Finder wrote") }));

    expect([answer.status, answer.stderr.trim()]).toEqual([1, "The disk image's window cannot be read: the layout file is not one Finder writes."]);
  });

  it("exits 2 when it is not told where the image is", () => {
    expect(run().status).toBe(2);
  });

  it("writes the layout again over its own file, cut to its new length, and reads the window back", () => {
    const root = volume({ layout: layoutFile(asFinderLeavesIt(), { split: true }) });
    const file = join(root, ".DS_Store");
    const before = statSync(file);
    const expected = layoutAgain(readFileSync(file));
    const answer = run("--again", root);
    const after = statSync(file);

    expect([answer.status, after.ino, after.size, readFileSync(file).equals(expected)]).toEqual([0, before.ino, expected.length, true]);
    expect(answer.stdout).toContain("the disk image's window:");
  });

  it("says so and exits 1 when the image holds no layout to write again", () => {
    const answer = run("--again", volume({ layout: null }));

    expect([answer.status, answer.stderr.trim()]).toEqual([1, "The disk image holds no layout of its window to write again."]);
  });

  it("says why and exits 1 on a layout it cannot write again, and leaves it as it was", () => {
    const layout = Buffer.from("a file that only holds these words, and nothing Finder wrote");
    const root = volume({ layout });
    const answer = run("--again", root);

    expect([answer.status, answer.stderr.trim(), readFileSync(join(root, ".DS_Store")).equals(layout)]).toEqual([
      1,
      "The disk image's layout cannot be written again: the layout file is not one Finder writes.",
      true,
    ]);
  });

  it("exits 1 when the window written again is not what was asked for", () => {
    const answer = run("--again", volume({ layout: layoutFile(asFinderLeavesIt({ options: viewOptions(null) })) }));

    expect([answer.status, answer.stderr]).toEqual([1, expect.stringContaining("It has no picture behind it")]);
  });
});

// hdiutil as far as the release asks it: an image's bytes name the volume it holds, a folder among
// the layouts. It is attached by copying that folder into the mount point and let go of by emptying
// it; one attached read-write is kept first, as a folder of its own the image then names. Letting go
// of a folder nothing is attached at fails, as it does for the real one. It is converted by copying
// it. Everything it is asked is written down.
const HDIUTIL = `#!/bin/bash
printf 'hdiutil %s\\n' "$*" >>"$CALLS"
command=$1
shift
case "$command" in
  attach)
    if [ -n "$ATTACH_FAILS" ]; then exit 1; fi
    writable=
    while [ $# -gt 1 ]; do
      case "$1" in
        -mountpoint) at=$2; shift ;;
        -readwrite) writable=1 ;;
      esac
      shift
    done
    cp -R "$LAYOUTS/$(cat "$1")/." "$at/"
    printf '%s\\n' "$at" >>"$MOUNTS"
    if [ -n "$writable" ]; then printf '%s' "$1" >"$at.image"; fi
    ;;
  detach)
    if [ -n "$DETACH_FAILS" ]; then exit 1; fi
    for word in "$@"; do at=$word; done
    grep -qxF "$at" "$MOUNTS" || exit 1
    { grep -vxF "$at" "$MOUNTS" || true; } >"$MOUNTS.rest"
    mv "$MOUNTS.rest" "$MOUNTS"
    if [ -f "$at.image" ]; then
      kept="written-$(find "$LAYOUTS" -mindepth 1 -maxdepth 1 | wc -l | tr -d ' ')"
      mkdir "$LAYOUTS/$kept"
      cp -R "$at/." "$LAYOUTS/$kept/"
      printf '%s' "$kept" >"$(cat "$at.image")"
      rm "$at.image"
    fi
    find "$at" -mindepth 1 -delete
    ;;
  convert)
    while [ $# -gt 0 ]; do
      case "$1" in
        -o) out=$2; shift ;;
        -format) format=$2; shift ;;
        -imagekey) shift ;;
        -*) ;;
        *) from=$1 ;;
      esac
      shift
    done
    if [ "$CONVERT_FAILS" = "$format" ]; then exit 1; fi
    cp "$from" "$out"
    ;;
  *) exit 2 ;;
esac
`;

/** The mount points the script named to hdiutil: `mktemp` makes them in the account's own temporary folder on macOS, whatever TMPDIR says. */
const mountedAt = (calls) => calls.flatMap((call) => /-mountpoint (\S+)/.exec(call)?.[1] ?? []);

/** Where the script made the image writable, which its first question to hdiutil names; throws where it named none, so that nothing is said to be gone that was never there. */
function madeWritable(asked) {
  const writable = /-format UDRW -o (\S+)$/.exec(asked[0] ?? "")?.[1];
  if (!writable) throw new Error("the script made no writable image");
  return writable;
}

// codesign as far as the release asks it: it writes down what it was asked, and fails when told to.
const CODESIGN = `#!/bin/bash
printf 'codesign %s\\n' "$*" >>"$CALLS"
if [ -n "$SIGNING_FAILS" ]; then exit 1; fi
`;

// A build that takes the next line of its plan: an image whose window is that layout, a build that
// fails, or one that makes no image. It writes down how many images it found when it started.
const BUILD = `#!/bin/bash
next=$(head -n 1 "$PLAN")
tail -n +2 "$PLAN" >"$PLAN.left" && mv "$PLAN.left" "$PLAN"
there=$(find "$BUNDLES" -name '*.dmg' | wc -l | tr -d ' ')
printf 'build %s over %s images\\n' "$next" "$there" >>"$CALLS"
case "$next" in
  fails) exit 3 ;;
  nothing) exit 0 ;;
esac
mkdir -p "$BUNDLES/dmg"
printf '%s' "$next" >"$BUNDLES/dmg/Lyonoyl Mail_0.0.0_aarch64.dmg"
`;

/** Runs the loop over builds that follow `plan`, and says what came of it. */
function makeImage(plan, { attachFails = false, detachFails = false } = {}) {
  const root = folder();
  const path = (name) => join(root, name);
  for (const name of ["bin", "bundle", "layouts"]) mkdirSync(path(name));
  writeFileSync(path("bin/hdiutil"), HDIUTIL);
  writeFileSync(path("bin/build"), BUILD);
  chmodSync(path("bin/hdiutil"), 0o755);
  chmodSync(path("bin/build"), 0o755);
  for (const [name, options] of [
    ["styled", viewOptions(ASKED.background)],
    ["bare", viewOptions(null)],
  ]) {
    mkdirSync(path(`layouts/${name}/.background`), { recursive: true });
    writeFileSync(path(`layouts/${name}/.background/${ASKED.background}`), "a picture");
    writeFileSync(path(`layouts/${name}/.DS_Store`), layoutFile(laidOut({ options })));
  }
  writeFileSync(path("plan"), plan.map((step) => `${step}\n`).join(""));
  writeFileSync(path("calls"), "");
  writeFileSync(path("mounts"), "");

  const script = [
    "set -euo pipefail",
    `. "${PROGRESS}"`,
    `. "${IMAGE_WINDOW}"`,
    "trap 'progress_end $?' EXIT",
    'progress_begin demo Stage "The build"',
    'progress_step "The build"',
    `made_with_its_window "${path("bundle")}" "${path("bin/build")}"`,
    'echo "image=[$image]"',
  ].join("\n");
  const answer = spawnSync("/bin/bash", ["-c", script], {
    cwd: root,
    encoding: "utf8",
    timeout: 30_000,
    env: {
      ...process.env,
      PATH: `${path("bin")}:${process.env.PATH}`,
      CALLS: path("calls"),
      MOUNTS: path("mounts"),
      PLAN: path("plan"),
      BUNDLES: path("bundle"),
      LAYOUTS: path("layouts"),
      ATTACH_FAILS: attachFails ? "1" : "",
      DETACH_FAILS: detachFails ? "1" : "",
    },
  });
  const calls = readFileSync(path("calls"), "utf8").trim().split("\n").filter(Boolean);
  return {
    answer,
    builds: calls.filter((call) => call.startsWith("build ")),
    asked: calls.filter((call) => call.startsWith("hdiutil ")),
    left: mountedAt(calls).filter((at) => existsSync(at)),
    image: join(path("bundle"), "dmg/Lyonoyl Mail_0.0.0_aarch64.dmg"),
  };
}

// osascript in a terminal macOS lets control Finder, or in one it does not. An application's own name
// it says by itself either way, as the real one does; anything else is for Finder to answer, and a
// terminal that may not ask it gets macOS's refusal. Everything it is asked is written down.
const OSASCRIPT = `#!/bin/bash
printf '%s\\n' "$*" >>"$CALLS"
case "$*" in
  *' to get name') echo Finder; exit 0 ;;
esac
if [ -n "$REFUSED" ]; then
  echo '28:52: execution error: Not authorized to send Apple events to Finder. (-1743)' >&2
  exit 1
fi
echo 'Macintosh HD'
`;

/** Asks whether Finder answers, in a terminal that may control it or, where `refused`, may not. */
function askFinder({ refused = false } = {}) {
  const root = folder();
  mkdirSync(join(root, "bin"));
  writeFileSync(join(root, "bin/osascript"), OSASCRIPT);
  chmodSync(join(root, "bin/osascript"), 0o755);
  writeFileSync(join(root, "calls"), "");
  const script = ["set -euo pipefail", `. "${IMAGE_WINDOW}"`, "if finder_answers; then echo answers; else echo refused; fi"].join("\n");
  const answer = spawnSync("/bin/bash", ["-c", script], {
    cwd: root,
    encoding: "utf8",
    timeout: 30_000,
    env: { ...process.env, PATH: `${join(root, "bin")}:${process.env.PATH}`, CALLS: join(root, "calls"), REFUSED: refused ? "1" : "" },
  });
  return { said: answer.stdout.trim(), error: answer.stderr, asked: readFileSync(join(root, "calls"), "utf8").trim().split("\n") };
}

describe("asking Finder before anything is built", () => {
  it("answers where the terminal may control Finder", () => {
    expect(askFinder()).toEqual({ said: "answers", error: "", asked: [expect.stringContaining("Finder")] });
  });

  it("is refused where the terminal may not, though AppleScript still says Finder's name by itself", () => {
    expect(askFinder({ refused: true })).toEqual({ said: "refused", error: "", asked: [expect.stringContaining("Finder")] });
  });

  it("is what the release asks before it checks or builds anything", () => {
    const release = readFileSync(resolve("scripts/release/macos.sh"), "utf8");
    const at = (text) => release.indexOf(text);

    expect(at("if ! finder_answers; then")).toBeGreaterThan(at('progress_step "$STAGE_FINDER"'));
    expect(at("if ! finder_answers; then")).toBeLessThan(at('progress_step "$STAGE_CHECK"'));
  });
});

// Run where the release runs: it finds its image with BSD's xargs, which runs nothing on no input,
// where GNU's lists the folder it was started in.
describe.runIf(process.platform === "darwin")("making the disk image until its window is what was asked for", () => {
  it("takes the image of a build whose window is what was asked for, after that one build", () => {
    const { answer, builds, image } = makeImage(["styled", "styled"]);

    expect([answer.status, builds, answer.stdout.trim().split("\n").pop()]).toEqual([0, ["build styled over 0 images"], `image=[${image}]`]);
  });

  it("reads the image attached read-only and out of Finder's sight, and lets go of it", () => {
    const { asked, left } = makeImage(["styled"]);

    expect(asked).toHaveLength(2);
    expect(asked[0]).toMatch(/^hdiutil attach -readonly -nobrowse -noautoopen -mountpoint /);
    expect(asked[1]).toMatch(/^hdiutil detach /);
    expect(left).toEqual([]);
  });

  it("throws away an image without its picture, and takes the next build's when it comes out right", () => {
    const { answer, builds } = makeImage(["bare", "styled"]);

    expect([answer.status, builds]).toEqual([0, ["build bare over 0 images", "build styled over 0 images"]]);
    expect(answer.stdout).toContain("So the disk image is made again: build 2 of 3.");
  });

  it("takes the image of the last build allowed when it comes out right", () => {
    const { answer, builds } = makeImage(["bare", "bare", "styled"]);

    expect([answer.status, builds.length]).toEqual([0, 3]);
  });

  it("stops the release once three builds have made an image without its picture, and builds no fourth", () => {
    const { answer, builds } = makeImage(["bare", "bare", "bare", "styled"]);

    expect([answer.status, builds.length]).toEqual([1, 3]);
    expect(answer.stderr).toContain("was not what tauri.conf.json asks for in any of the 3 builds, so the release stops here.");
  });

  it("stops at once, with the build's own status, when the build fails", () => {
    const { answer, builds, asked } = makeImage(["fails", "styled"]);

    expect([answer.status, builds.length, asked]).toEqual([3, 1, []]);
  });

  it("stops when the build made no image, and attaches nothing", () => {
    const { answer, asked } = makeImage(["nothing", "styled"]);

    expect([answer.status, asked]).toEqual([1, []]);
    expect(answer.stderr).toContain("The build made no disk image, so there is nothing to release.");
  });

  it("stops when the image cannot be attached, and leaves no mount point behind", () => {
    const { answer, builds, left } = makeImage(["styled", "styled"], { attachFails: true });

    expect([answer.status, builds.length, left]).toEqual([1, 1, []]);
    expect(answer.stderr).toContain("could not be attached to read its window.");
  });

  it("stops when the image read cannot be let go of", () => {
    const { answer, builds } = makeImage(["styled", "styled"], { detachFails: true });

    expect([answer.status, builds.length]).toEqual([1, 1]);
    expect(answer.stderr).toContain("could not be let go of.");
  });
});

/** Writes the layout of an image holding `layout` again, as the release does, and says what came of it. */
function layOutAgain({ layout = layoutFile(asFinderLeavesIt()), fails = {} } = {}) {
  const root = folder();
  const path = (name) => join(root, name);
  for (const name of ["bin", "dmg", "layouts/finder/.background"]) mkdirSync(path(name), { recursive: true });
  writeFileSync(path("bin/hdiutil"), HDIUTIL);
  writeFileSync(path("bin/codesign"), CODESIGN);
  chmodSync(path("bin/hdiutil"), 0o755);
  chmodSync(path("bin/codesign"), 0o755);
  writeFileSync(path(`layouts/finder/.background/${ASKED.background}`), "a picture");
  writeFileSync(path("layouts/finder/.DS_Store"), layout);
  const image = path("dmg/Lyonoyl Mail_0.0.0_aarch64.dmg");
  writeFileSync(image, "finder");
  writeFileSync(path("calls"), "");
  writeFileSync(path("mounts"), "");

  const script = [
    "set -euo pipefail",
    `. "${PROGRESS}"`,
    `. "${IMAGE_WINDOW}"`,
    "trap 'progress_end $?' EXIT",
    'progress_begin demo Stage "The build"',
    'progress_step "The build"',
    `laid_out_again "${image}"`,
  ].join("\n");
  const answer = spawnSync("/bin/bash", ["-c", script], {
    cwd: root,
    encoding: "utf8",
    timeout: 30_000,
    env: {
      ...process.env,
      PATH: `${path("bin")}:${process.env.PATH}`,
      CALLS: path("calls"),
      MOUNTS: path("mounts"),
      LAYOUTS: path("layouts"),
      APPLE_SIGNING_IDENTITY: "Developer ID Application: Something (XXXXXXXXXX)",
      ATTACH_FAILS: fails.attach ? "1" : "",
      DETACH_FAILS: fails.detach ? "1" : "",
      CONVERT_FAILS: fails.convert ?? "",
      SIGNING_FAILS: fails.signing ? "1" : "",
    },
  });
  const volumeNow = readFileSync(image, "utf8");
  const asked = readFileSync(path("calls"), "utf8").trim().split("\n").filter(Boolean);
  return {
    answer,
    asked,
    left: [dirname(madeWritable(asked))].filter((at) => existsSync(at)),
    image,
    layout: readFileSync(path(`layouts/${volumeNow}/.DS_Store`)),
    kept: volumeNow,
  };
}

describe("writing the window's layout again inside the image", () => {
  it("puts the image back where it was, holding the layout written again", () => {
    const { answer, layout, kept } = layOutAgain();

    expect([answer.status, kept, recordsOf(layout).map(({ code }) => code)]).toEqual([0, "written-1", ["bwsp", "icvp", "vSrn", "Iloc", "Iloc", "Iloc"]]);
    expect(holds(layout, BUILDER)).toBe(false);
  });

  it("makes the image writable, attaches it out of Finder's sight, compresses it as the bundler does, and signs it last", () => {
    const { asked, image } = layOutAgain();

    expect(asked).toEqual([
      expect.stringMatching(new RegExp(`^hdiutil convert -quiet ${image.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")} -format UDRW -o .*/writable\\.dmg$`)),
      expect.stringMatching(/^hdiutil attach -readwrite -nobrowse -noautoopen -mountpoint (.*)\/at .*\/writable\.dmg$/),
      expect.stringMatching(/^hdiutil detach .*\/at$/),
      expect.stringMatching(/^hdiutil convert -quiet .*\/writable\.dmg -format UDZO -imagekey zlib-level=9 -o .*\/image\.dmg$/),
      `codesign --force --sign Developer ID Application: Something (XXXXXXXXXX) --timestamp ${image}`,
    ]);
  });

  it("leaves nothing behind it", () => {
    expect(layOutAgain().left).toEqual([]);
  });

  it("stops when the layout cannot be written again, lets go of the image, and compresses and signs nothing", () => {
    const { answer, asked, left, kept } = layOutAgain({ layout: Buffer.from("a file that only holds these words") });

    expect([answer.status, asked.slice(0, 3).map((call) => call.split(" ").slice(0, 2).join(" ")), asked.filter((call) => call.startsWith("hdiutil convert")).length, asked.some((call) => call.startsWith("codesign")), left, kept]).toEqual([
      1,
      ["hdiutil convert", "hdiutil attach", "hdiutil detach"],
      1,
      false,
      [],
      "finder",
    ]);
    expect(answer.stderr).toContain("cannot be written again");
  });

  it("stops when the window written again is not what was asked for, and signs nothing", () => {
    const { answer, asked } = layOutAgain({ layout: layoutFile(asFinderLeavesIt({ options: viewOptions(null) })) });

    expect([answer.status, asked.some((call) => call.startsWith("codesign"))]).toEqual([1, false]);
  });

  it("stops when the image cannot be made writable, and attaches nothing", () => {
    const { answer, asked, left } = layOutAgain({ fails: { convert: "UDRW" } });

    expect([answer.status, asked.some((call) => call.startsWith("hdiutil attach")), left]).toEqual([1, false, []]);
    expect(answer.stderr).toContain("could not be made writable");
  });

  it("stops when the image cannot be attached, and leaves nothing behind", () => {
    const { answer, left } = layOutAgain({ fails: { attach: true } });

    expect([answer.status, left]).toEqual([1, []]);
    expect(answer.stderr).toContain("could not be attached to write its window's layout again");
  });

  it("stops when the image cannot be let go of, and signs nothing", () => {
    const { answer, asked } = layOutAgain({ fails: { detach: true } });

    expect([answer.status, asked.some((call) => call.startsWith("codesign"))]).toEqual([1, false]);
    expect(answer.stderr).toContain("could not be let go of");
  });

  it("stops when the image cannot be compressed again, and signs nothing", () => {
    const { answer, asked, kept } = layOutAgain({ fails: { convert: "UDZO" } });

    expect([answer.status, asked.some((call) => call.startsWith("codesign")), kept]).toEqual([1, false, "finder"]);
    expect(answer.stderr).toContain("could not be compressed again");
  });

  it("stops when the image cannot be signed again", () => {
    const { answer } = layOutAgain({ fails: { signing: true } });

    expect(answer.status).toBe(1);
    expect(answer.stderr).toContain("could not be signed again");
  });
});
