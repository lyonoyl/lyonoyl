import { spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { afterEach, describe, expect, it } from "vitest";

import { askedFor, CONFIGURATION, namedBy, plistOf, recordsOf, whatIsMissing, windowAt } from "./image-window.mjs";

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

/**
 * A Finder alias naming `name`: the 150 bytes before its tagged parts, with the name cut to 31
 * characters fifty in, then the whole name as part 14 unless `whole` is false.
 */
function alias(name, { whole = true, version = 2 } = {}) {
  const fixed = Buffer.alloc(150);
  fixed.writeUInt16BE(version, 6);
  const cut = name.slice(0, 31);
  fixed[50] = cut.length;
  fixed.write(cut, 51, "latin1");
  const parts = [];
  if (whole) {
    const body = Buffer.concat([Buffer.alloc(2), utf16(name)]);
    body.writeUInt16BE(name.length, 0);
    const head = Buffer.alloc(4);
    head.writeUInt16BE(14, 0);
    head.writeUInt16BE(body.length, 2);
    parts.push(head, body);
  }
  const bytes = Buffer.concat([fixed, ...parts, Buffer.from("ffff0000", "hex")]);
  bytes.writeUInt16BE(bytes.length, 4);
  return bytes;
}

/** The view options Finder writes for a window with `picture` behind it, or a color where it is null. */
function viewOptions(picture, { type = picture ? 2 : 0, named = picture } = {}) {
  return plist({
    backgroundColorBlue: real(1),
    showIconPreview: true,
    textSize: real(12),
    backgroundType: type,
    gridOffsetX: real(0),
    viewOptionsVersion: wide(1),
    arrangeBy: "none",
    iconSize: real(picture ? 128 : 48),
    gridSpacing: real(100),
    ...(named ? { backgroundImageAlias: alias(named) } : {}),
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
});

// hdiutil as far as the loop asks it: an image is attached by copying the layout its bytes name into
// the mount point, and let go of by emptying it. Everything it is asked is written down.
const HDIUTIL = `#!/bin/bash
printf 'hdiutil %s\\n' "$*" >>"$CALLS"
command=$1
shift
case "$command" in
  attach)
    if [ -n "$ATTACH_FAILS" ]; then exit 1; fi
    while [ $# -gt 1 ]; do
      if [ "$1" = -mountpoint ]; then at=$2; shift; fi
      shift
    done
    cp -R "$LAYOUTS/$(cat "$1")/." "$at/"
    ;;
  detach)
    if [ -n "$DETACH_FAILS" ]; then exit 1; fi
    for word in "$@"; do at=$word; done
    find "$at" -mindepth 1 -delete
    ;;
  *) exit 2 ;;
esac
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
  for (const name of ["bin", "bundle", "temporary", "layouts"]) mkdirSync(path(name));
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
      TMPDIR: path("temporary"),
      CALLS: path("calls"),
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
    left: readdirSync(path("temporary")),
    image: join(path("bundle"), "dmg/Lyonoyl Mail_0.0.0_aarch64.dmg"),
  };
}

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
