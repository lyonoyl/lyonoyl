import { createHash } from "node:crypto";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { afterEach, describe, expect, it } from "vitest";

import {
  KINDS,
  arMembers,
  asked,
  asks,
  controlFields,
  debianPackage,
  elfProcessor,
  elfSection,
  gatekeeperSaid,
  isAppImage,
  namesHeld,
  peProcessor,
  peSigned,
  productVersion,
  recordName,
  releaseEnvironment,
  releaseFolder,
  signedOf,
  summed,
  sumsOf,
  SYSTEMS,
  tarFile,
  unmarked,
  versionFolders,
  versionIn,
} from "./installers.mjs";
import { thisMachine } from "./traces.mjs";

/** The first bytes of an ELF file whose code is for `machine`, little-endian unless said. */
function elf(machine, { bigEndian = false, appImage = null, length = 64 } = {}) {
  const bytes = Buffer.alloc(length);
  bytes.writeUInt32BE(0x7f454c46, 0);
  bytes[4] = 2;
  bytes[5] = bigEndian ? 2 : 1;
  if (appImage !== null) {
    bytes.write("AI", 8, "latin1");
    bytes[10] = appImage;
  }
  if (bigEndian) bytes.writeUInt16BE(machine, 18);
  else bytes.writeUInt16LE(machine, 18);
  return bytes;
}

/** A Windows program's headers, for `machine`, with a version resource naming `version` where given. */
function pe(machine, { version = null, padding = 2, at = 0x80 } = {}) {
  const head = Buffer.alloc(at + 24);
  head.write("MZ", 0, "latin1");
  head.writeUInt32LE(at, 0x3c);
  head.write("PE\0\0", at, "latin1");
  head.writeUInt16LE(machine, at + 4);
  if (version === null) return head;
  const resource = Buffer.concat([
    Buffer.from("ProductVersion\0", "utf16le"),
    Buffer.alloc(padding),
    Buffer.from(`${version}\0`, "utf16le"),
  ]);
  return Buffer.concat([head, resource]);
}

/** A tar archive holding `files`, by path, as the bundler writes one: `./` in front of each. */
function tar(files) {
  const blocks = [];
  for (const [path, body] of Object.entries(files)) {
    const header = Buffer.alloc(512);
    header.write(`./${path}`, 0, "latin1");
    header.write("0000644\0", 100, "latin1");
    header.write(`${body.length.toString(8).padStart(11, "0")}\0`, 124, "latin1");
    header.write("ustar\0", 257, "latin1");
    blocks.push(header, body, Buffer.alloc((512 - (body.length % 512)) % 512));
  }
  return Buffer.concat([...blocks, Buffer.alloc(1024)]);
}

/** An `ar` archive holding `members`, by name, as a `.deb` is laid out. */
function ar(members) {
  const parts = [Buffer.from("!<arch>\n", "latin1")];
  for (const [name, body] of Object.entries(members)) {
    const header = Buffer.alloc(60, " ");
    header.write(`${name}/`, 0, "latin1");
    header.write(String(body.length), 48, "latin1");
    header.write("`\n", 58, "latin1");
    parts.push(header, body, body.length % 2 ? Buffer.from("\n") : Buffer.alloc(0));
  }
  return Buffer.concat(parts);
}

const CONTROL = "Package: lyonoyl-mail\nVersion: 1.1.0\nArchitecture: arm64\nDescription: An email client\n with a second line\n";

/** A `.deb` as the bundler makes one, with what its control file says and the program it installs. */
function deb({ control = CONTROL, program = elf(0xb7), compressed = "gz" } = {}) {
  const pack = (files) => (compressed === "gz" ? gzipSync(tar(files)) : tar(files));
  const suffix = compressed === "gz" ? ".tar.gz" : compressed === "none" ? ".tar" : `.tar.${compressed}`;
  return ar({
    "debian-binary": Buffer.from("2.0\n"),
    [`control${suffix}`]: pack({ control: Buffer.from(control) }),
    [`data${suffix}`]: pack(program ? { "usr/bin/lyonoyl": program } : { "usr/share/doc/readme": Buffer.from("text") }),
  });
}

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..");

describe("the version a build is for, and what the command is asked", () => {
  it("reads the version from [workspace.package], and from nowhere else in Cargo.toml", () => {
    const toml = '[package]\nversion = "9.9.9"\n\n[workspace.package]\nedition = "2024"\nversion = "1.1.0"\n\n[workspace]\nmembers = []\n';

    expect(versionIn(toml)).toBe("1.1.0");
    expect(versionIn('[workspace.package]\nversion = "1.2.3"')).toBe("1.2.3");
    expect(versionIn('[package]\nversion = "1.1.0"\n')).toBeNull();
  });

  it("builds for this machine's processor, without the tests and with the identity file's client, where nothing else is asked", () => {
    expect(asks([])).toEqual({ processor: null, tests: false, clientOnStdin: false });
  });

  it("takes a processor, the tests and the client on standard input, in any order, a word given twice once", () => {
    expect(asks(["--client-on-stdin", "--x64", "--tests"])).toEqual({ processor: "x64", tests: true, clientOnStdin: true });
    expect(asks(["--arm64", "--arm64"])).toEqual({ processor: "arm64", tests: false, clientOnStdin: false });
  });

  it("refuses both processors at once, and names every word it does not take", () => {
    expect(asks(["--arm64", "--x64"])).toEqual({ problem: "One of --arm64 and --x64, not both." });
    expect(asks(["--x86", "x64", "--tests"]).problem).toBe(
      "Not something this takes: --x86 x64. A build is asked for by its own command: npm run app:release for this machine's processor, npm run app:release:tests with the Rust tests run first, or the system and the processor, as npm run app:release:windows:x64.",
    );
  });

  it("finds a build for this machine's own target in target/release, and one for another under that target's name", () => {
    expect(releaseFolder("/work/lyonoyl", "aarch64-apple-darwin", "aarch64-apple-darwin")).toBe("/work/lyonoyl/target/release");
    expect(releaseFolder("/work/lyonoyl", "x86_64-apple-darwin", "aarch64-apple-darwin")).toBe("/work/lyonoyl/target/x86_64-apple-darwin/release");
  });

  it("keeps a build's record under the system and the processor it is for", () => {
    expect(recordName("windows", "x64")).toBe("windows-x64.json");
  });
});

/** A Windows program's headers down to its data directories: PE32+ where `wide`, a certificate table `certificate` bytes long, `counted` directories, and `cut` bytes short. */
function pe32({ wide = false, certificate = 0, counted = 16, cut = 0 } = {}) {
  const at = 0x80;
  const optional = at + 24;
  const fixed = wide ? 112 : 96;
  const bytes = Buffer.alloc(optional + fixed + 16 * 8);
  bytes.write("MZ", 0, "latin1");
  bytes.writeUInt32LE(at, 0x3c);
  bytes.write("PE\0\0", at, "latin1");
  bytes.writeUInt16LE(0x14c, at + 4);
  bytes.writeUInt16LE(wide ? 0x20b : 0x10b, optional);
  bytes.writeUInt32LE(counted, optional + (wide ? 108 : 92));
  bytes.writeUInt32LE(certificate ? 0x4000 : 0, optional + fixed + 32);
  bytes.writeUInt32LE(certificate, optional + fixed + 36);
  return cut ? bytes.subarray(0, bytes.length - cut) : bytes;
}

/** An ELF file holding `sections`, by name, then the table of their names: 64-bit and little-endian unless said. */
function elfWith(sections, { wide = true, bigEndian = false, namesAt = null } = {}) {
  const entries = [...Object.entries(sections), [".shstrtab", null]];
  let strings = "\0";
  const nameAt = entries.map(([name]) => {
    const at = strings.length;
    strings += `${name}\0`;
    return at;
  });
  const bodies = entries.map(([, body]) => body ?? Buffer.from(strings, "latin1"));
  const entrySize = wide ? 64 : 40;
  let offset = wide ? 64 : 52;
  const placed = bodies.map((body) => {
    const at = offset;
    offset += body.length;
    return at;
  });
  const table = offset;
  // Section 0 is the empty one every ELF file begins its table with.
  const count = entries.length + 1;
  const bytes = Buffer.alloc(table + count * entrySize);
  bytes.writeUInt32BE(0x7f454c46, 0);
  bytes[4] = wide ? 2 : 1;
  bytes[5] = bigEndian ? 2 : 1;
  const half = (value, at) => (bigEndian ? bytes.writeUInt16BE(value, at) : bytes.writeUInt16LE(value, at));
  const word = (value, at) => (bigEndian ? bytes.writeUInt32BE(value, at) : bytes.writeUInt32LE(value, at));
  const long = (value, at) => (wide ? (bigEndian ? bytes.writeBigUInt64BE(BigInt(value), at) : bytes.writeBigUInt64LE(BigInt(value), at)) : word(value, at));
  half(0xb7, 18);
  long(table, wide ? 0x28 : 0x20);
  half(entrySize, wide ? 0x3a : 0x2e);
  half(count, wide ? 0x3c : 0x30);
  half(namesAt ?? count - 1, wide ? 0x3e : 0x32);
  bodies.forEach((body, index) => {
    body.copy(bytes, placed[index]);
    const at = table + (index + 1) * entrySize;
    word(nameAt[index], at);
    long(placed[index], at + (wide ? 0x18 : 0x10));
    long(body.length, at + (wide ? 0x20 : 0x14));
  });
  return bytes;
}

describe("whether an installer is signed, read from the file", () => {
  it("takes a Windows program whose certificate table holds something as signed, in either kind of header", () => {
    expect([peSigned(pe32({ certificate: 0x2000 })), peSigned(pe32({ wide: true, certificate: 0x2000 }))]).toEqual([true, true]);
    expect([peSigned(pe32()), peSigned(pe32({ wide: true }))]).toEqual([false, false]);
    expect(signedOf("nsis", pe32({ certificate: 0x2000 }))).toBe(true);
  });

  it("takes nothing as signed where the headers stop before the table, count too few directories, or are not a program's", () => {
    expect(peSigned(pe32({ certificate: 0x2000, cut: 100 }))).toBe(false);
    expect(peSigned(pe32({ certificate: 0x2000, counted: 4 }))).toBe(false);
    expect([peSigned(pe(0xaa64)), peSigned(Buffer.from("text"))]).toEqual([false, false]);
  });

  it("finds an ELF file's section by its name, whatever its width and byte order", () => {
    const note = Buffer.from("the note's bytes");

    expect(elfSection(elfWith({ ".text": Buffer.from("code"), ".note": note }), ".note")).toEqual(note);
    expect(elfSection(elfWith({ ".note": note }, { wide: false, bigEndian: true }), ".note")).toEqual(note);
    expect(elfSection(elfWith({ ".text": Buffer.from("code") }), ".note")).toBeNull();
  });

  it("finds no section in a file cut short, one whose table of names is not in its table, or one that is not ELF", () => {
    const whole = elfWith({ ".note": Buffer.from("bytes") });

    expect(elfSection(whole.subarray(0, whole.length - 10), ".note")).toBeNull();
    expect(elfSection(elfWith({ ".note": Buffer.from("bytes") }, { namesAt: 3 }), ".note")).toBeNull();
    expect(elfSection(Buffer.from("text"), ".note")).toBeNull();
  });

  it("takes an AppImage as signed only where its signature section holds anything but zeros", () => {
    expect(signedOf("appimage", elfWith({ ".sha256_sig": Buffer.alloc(1024) }))).toBe(false);
    expect(signedOf("appimage", elfWith({ ".sha256_sig": Buffer.concat([Buffer.alloc(1023), Buffer.from([1])]) }))).toBe(true);
    expect(signedOf("appimage", elfWith({ ".text": Buffer.from("code") }))).toBe(false);
  });

  it("takes a Debian package as signed where it holds the member a signing tool adds", () => {
    expect(signedOf("deb", deb())).toBe(false);
    expect(signedOf("deb", ar({ "debian-binary": Buffer.from("2.0\n"), _gpgbuilder: Buffer.from("a signature") }))).toBe(true);
  });

  it("reads Gatekeeper's word on a disk image: signed and notarized, signed alone, or neither", () => {
    expect(gatekeeperSaid("/work/a.dmg: accepted\nsource=Notarized Developer ID\norigin=Developer ID Application: A Maker")).toEqual({ signed: true, notarized: true });
    expect(gatekeeperSaid("/work/a.dmg: accepted\nsource=Developer ID\n")).toEqual({ signed: true, notarized: false });
    expect(gatekeeperSaid("/work/a.dmg: rejected\nsource=Unnotarized Developer ID\n")).toEqual({ signed: false, notarized: false });
    expect(gatekeeperSaid("/work/a.dmg: accepted\nsource=Apple System\n")).toEqual({ signed: false, notarized: false });
    expect(gatekeeperSaid("")).toEqual({ signed: false, notarized: false });
  });
});

describe("what a file holds code for, read from the file", () => {
  it("reads an ELF file's processor in either byte order", () => {
    expect([elfProcessor(elf(0xb7)), elfProcessor(elf(0x3e)), elfProcessor(elf(0xb7, { bigEndian: true }))]).toEqual(["arm64", "x64", "arm64"]);
    expect(elfProcessor(elf(0x28))).toBe("machine 40");
  });

  it("takes nothing that is not an ELF file, or too short to be one, as one", () => {
    expect([elfProcessor(Buffer.from("#!/bin/sh\necho hello\n")), elfProcessor(elf(0xb7).subarray(0, 19)), elfProcessor(Buffer.alloc(0))]).toEqual([null, null, null]);
  });

  it("reads a Windows program's processor from the header its first bytes point at", () => {
    expect([peProcessor(pe(0xaa64)), peProcessor(pe(0x8664)), peProcessor(pe(0x14c)), peProcessor(pe(0x1c4))]).toEqual(["arm64", "x64", "x86", "machine 452"]);
  });

  it("takes nothing whose header is not where its first bytes point as a Windows program", () => {
    const astray = pe(0xaa64);
    astray.writeUInt32LE(astray.length + 100, 0x3c);
    const unsigned = pe(0xaa64);
    unsigned.write("XX", 0, "latin1");
    const unmarked = pe(0xaa64);
    unmarked.write("NE", 0x80, "latin1");

    expect([peProcessor(astray), peProcessor(unsigned), peProcessor(unmarked), peProcessor(Buffer.from("MZ"))]).toEqual([null, null, null, null]);
  });

  it("reads the version a Windows program's version resource names, whatever padding follows the key", () => {
    expect([productVersion(pe(0xaa64, { version: "1.1.0", padding: 2 })), productVersion(pe(0xaa64, { version: "1.1.0.0", padding: 0 }))]).toEqual(["1.1.0", "1.1.0.0"]);
  });

  it("passes over a key whose value is not a version, and finds none where there is none", () => {
    const words = Buffer.concat([Buffer.from("ProductVersion\0", "utf16le"), Buffer.from("Lyonoyl Mail\0", "utf16le")]);
    const later = Buffer.concat([words, pe(0xaa64, { version: "1.1.0" })]);

    expect([productVersion(later), productVersion(words), productVersion(pe(0xaa64))]).toEqual(["1.1.0", null, null]);
  });

  it("knows an AppImage of the second type by the mark after the ELF magic", () => {
    expect([isAppImage(elf(0xb7, { appImage: 2 })), isAppImage(elf(0xb7, { appImage: 1 })), isAppImage(elf(0xb7)), isAppImage(Buffer.from("AI\u0002"))]).toEqual([true, false, false, false]);
  });
});

describe("a Debian package, read without dpkg", () => {
  it("reads what the control file says and finds the program it installs", () => {
    const read = debianPackage(deb());

    expect(read.fields).toMatchObject({ Package: "lyonoyl-mail", Version: "1.1.0", Architecture: "arm64" });
    expect(elfProcessor(read.program)).toBe("arm64");
  });

  it("reads archives packed without compression as well", () => {
    expect(debianPackage(deb({ compressed: "none" })).fields.Version).toBe("1.1.0");
  });

  it("answers nothing for a package compressed in a way only dpkg reads, or for what is not a package", () => {
    expect([debianPackage(deb({ compressed: "xz" })), debianPackage(Buffer.from("not an archive")), debianPackage(ar({ "debian-binary": Buffer.from("2.0\n") }))]).toEqual([null, null, null]);
  });

  it("refuses an archive cut short rather than reading past its end", () => {
    const whole = deb();

    expect(arMembers(whole.subarray(0, whole.length - 40))).toBeNull();
  });

  it("finds a file in a tar archive with or without ./ in front, and answers nothing for one it does not hold", () => {
    const archive = tar({ control: Buffer.from("A: b\n") });

    expect([tarFile(archive, "control")?.toString(), tarFile(archive, "./control"), tarFile(archive, "md5sums")]).toEqual(["A: b\n", null, null]);
  });

  it("reads the fields of a control file, leaving a continued line to its field", () => {
    expect(controlFields(CONTROL)).toEqual({ Package: "lyonoyl-mail", Version: "1.1.0", Architecture: "arm64", Description: "An email client" });
  });
});

describe("what a made file is asked", () => {
  const want = { version: "1.1.0", processor: "arm64" };

  it("passes a package that is this version, for this processor, holding this processor's program", () => {
    expect(asked("deb", deb(), want)).toEqual({ problems: [], facts: ["version 1.1.0", "for arm64"] });
  });

  it("names each way a package is not what was built", () => {
    const other = deb({ control: CONTROL.replace("1.1.0", "1.0.9").replace("arm64", "amd64").replace("lyonoyl-mail", "lyonoyl"), program: elf(0x3e) });

    expect(asked("deb", other, want).problems).toEqual([
      "it installs the package lyonoyl, where lyonoyl-mail is expected",
      "it says it is version 1.0.9, and this tree is 1.1.0",
      "it says it is for amd64, and this build is for arm64",
      "the program it installs holds code for x64, and this build is for arm64",
    ]);
    expect(asked("deb", deb({ program: null }), want).problems).toEqual(["it does not install usr/bin/lyonoyl"]);
    expect(asked("deb", Buffer.from("text"), want).problems).toEqual(["it is not a Debian package this can read"]);
  });

  it("holds a package for x64 to Debian's name for it", () => {
    const x64 = deb({ control: CONTROL.replace("arm64", "amd64"), program: elf(0x3e) });

    expect(asked("deb", x64, { version: "1.1.0", processor: "x64" }).problems).toEqual([]);
  });

  it("asks an AppImage what it runs on", () => {
    expect(asked("appimage", elf(0xb7, { appImage: 2 }), want)).toEqual({ problems: [], facts: ["code for arm64"] });
    expect(asked("appimage", elf(0x3e, { appImage: 2 }), want).problems).toEqual(["it runs on x64, and this build is for arm64"]);
    expect(asked("appimage", elf(0xb7), want).problems).toEqual(["it is not an AppImage"]);
  });

  it("asks a Windows installer its version, and the program it installs its processor and version", () => {
    const program = pe(0xaa64, { version: "1.1.0" });

    expect(asked("nsis", pe(0x14c, { version: "1.1.0" }), { ...want, program })).toEqual({ problems: [], facts: ["version 1.1.0", "code for arm64"] });
    expect(asked("nsis", pe(0x14c, { version: "1.0.9" }), { ...want, program: pe(0x8664, { version: "1.0.9" }) }).problems).toEqual([
      "it says it installs version 1.0.9, and this tree is 1.1.0",
      "the program it installs holds code for x64, and this build is for arm64",
      "the program it installs says it is version 1.0.9, and this tree is 1.1.0",
    ]);
    expect(asked("nsis", Buffer.from("text"), { ...want, program }).problems).toEqual(["it is not a Windows program", "it says it installs version nothing it names, and this tree is 1.1.0"]);
  });

  it("names every kind of installer by the product, the system and the processor, and never the version, which is the folder's", () => {
    expect(Object.values(KINDS).map((kind) => kind.named("arm64"))).toEqual([
      "lyonoyl-mail-macos-arm64.dmg",
      "lyonoyl-mail-windows-arm64-setup.exe",
      "lyonoyl-mail-linux-arm64.AppImage",
      "lyonoyl-mail-linux-arm64.deb",
    ]);
    expect(Object.values(KINDS).map((kind) => kind.named("x64"))).toEqual([
      "lyonoyl-mail-macos-x64.dmg",
      "lyonoyl-mail-windows-x64-setup.exe",
      "lyonoyl-mail-linux-x64.AppImage",
      "lyonoyl-mail-linux-x64.deb",
    ]);
  });

  it("names what a copy on Windows takes to update itself beside its installer, and nothing beside a Mac's or Linux's", () => {
    expect(["arm64", "x64"].map((processor) => SYSTEMS.win32.update(processor))).toEqual(["lyonoyl-mail-windows-arm64.exe.gz", "lyonoyl-mail-windows-x64.exe.gz"]);
    expect(SYSTEMS.darwin.update).toBeUndefined();
    expect(SYSTEMS.linux.update).toBeUndefined();
  });

  it("names the Mac's image as the Mac's build writes it, and the release's archive as the release's own check reads it", () => {
    const build = readFileSync(join(root, "scripts", "release", "macos.sh"), "utf8");
    const release = readFileSync(join(root, "scripts", "release", "update.sh"), "utf8");
    const check = readFileSync(join(root, "src-tauri", "src", "infrastructure", "updates", "before_publishing", "mod.rs"), "utf8");
    const image = /named="\$\(dirname "\$image"\)\/([^"]+)"/.exec(build)?.[1] ?? "";
    // Set inside the loop over the images, so indented.
    const stem = /^\s*stem="([^"]+)"$/m.exec(release)?.[1] ?? "";
    const [, prefix = "", suffix = ""] = /installation: Installation::Mac,\s*start: "([^"]+)",\s*end: "([^"]+)"/.exec(check) ?? [];

    expect(release).toContain('cp "$image" "$out/$stem.dmg"');
    expect(release).toContain('name="$stem.app.tar.gz"');
    for (const processor of ["arm64", "x64"]) {
      expect(image.replace("$kind", processor)).toBe(KINDS.dmg.named(processor));
      expect(`${stem.replace("$label", processor)}.dmg`).toBe(KINDS.dmg.named(processor));
      expect(`${stem.replace("$label", processor)}.app.tar.gz`).toBe(`${prefix}${processor}${suffix}`);
    }
  });
});

describe("what an installer holds that names the machine it was made on", () => {
  // A machine of the test's own, so that what is found is known to the letter.
  const MACHINE = thisMachine({ home: "/work/sigma", account: "sigma", host: "sigma-7" });

  // What liblzma made, as NSIS packs, of two texts in UTF-16, as an installer's script holds its own:
  // the product's name and then a path, X:\work\sigma\target\release or $INSTDIR\lyonoyl.exe.
  const NAMING = "XQAAgAAAJgALmTvbaYGbZRIU8K18tVvIgAzSwEGc56WRjQK69tOB6fOYqee4UCajNJAyTYXYSTgaG1WUTYoo/giswCdu6h///g3AAA==";
  const NAMELESS = "XQAAgAAAJgALmTvbaYGbZRIU8K18tVvIgAzSt4JVSBZapBBQhQ0WbPtEuqWKqKy+Wa0NEWPhI6f//ulkAA==";

  const folders = [];
  afterEach(() => {
    while (folders.length) rmSync(folders.pop(), { recursive: true, force: true });
  });

  /** An installer as NSIS lays one out, with `packed` in it. */
  function nsis(packed) {
    const stream = Buffer.from(packed, "base64");
    const head = Buffer.alloc(28);
    head.write("efbeadde4e756c6c736f6674496e7374", 4, "hex");
    head.writeUInt32LE(head.length + stream.length + 4, 24);
    return Buffer.concat([pe(0xaa64), head, stream, Buffer.alloc(4)]);
  }

  /**
   * What `namesHeld` finds in an AppImage's stand-in: a program that, asked to unpack itself, makes
   * `files` and the `links` in the folder a real one makes, its contents written in it by their
   * numbers, so that it holds none of their words as it is, and ends with `status`. Says what is left
   * beside it, too.
   */
  function appImage(files, { links = {}, folder = "squashfs-root", status = 0 } = {}) {
    const beside = mkdtempSync(join(tmpdir(), "installers-"));
    folders.push(beside);
    const numbers = (text) => [...Buffer.from(text)].map((byte) => `\\${byte.toString(8).padStart(3, "0")}`).join("");
    const script = ["#!/bin/sh", '[ "$1" = --appimage-extract ] || exit 2', "put() { mkdir -p \"$(dirname \"$1\")\"; }"];
    for (const [name, body] of Object.entries(files)) script.push(`at=$(printf '${numbers(`${folder}/${name}`)}'); put "$at"; printf '${numbers(body)}' > "$at"`);
    for (const [name, target] of Object.entries(links)) script.push(`at=$(printf '${numbers(`${folder}/${name}`)}'); put "$at"; ln -s "$(printf '${numbers(target)}')" "$at"`);
    script.push(`exit ${status}`);
    const path = join(beside, "Lyonoyl Mail_1.1.0_aarch64.AppImage");
    writeFileSync(path, `${script.join("\n")}\n`);
    chmodSync(path, 0o755);
    return { ...namesHeld("appimage", path, readFileSync(path), MACHINE), left: readdirSync(beside) };
  }
  const PROGRAM = { "usr/bin/lyonoyl": "the program" };
  const ALONE = ["Lyonoyl Mail_1.1.0_aarch64.AppImage"];

  it("is nothing in a package that names none of it, read as the file it is and as both its archives", () => {
    expect(namesHeld("deb", "a.deb", deb(), MACHINE)).toEqual({ read: 3, sentences: [] });
  });

  it("is found in what a package's archives unpack to, the control file's as well as the program's", () => {
    const program = Buffer.concat([elf(0xb7), Buffer.from("/work/sigma/.cargo/registry")]);
    const control = `${CONTROL}Maintainer: sigma-7\n`;

    expect(namesHeld("deb", "a.deb", deb({ program }), MACHINE).sentences).toEqual(["data.tar.gz holds the home directory in one place"]);
    expect(namesHeld("deb", "a.deb", deb({ control }), MACHINE).sentences).toEqual(["control.tar.gz holds the computer's name in one place"]);
  });

  it("is unknown in a package packed in a way this does not read, which is said rather than passed over", () => {
    expect(namesHeld("deb", "a.deb", deb({ compressed: "zst" }), MACHINE).sentences).toEqual(["whether it names this machine is unknown: control.tar.zst is packed in a way this does not read"]);
  });

  it("is found in what a Windows installer unpacks to, its script's texts among it, and in the file itself", () => {
    expect(namesHeld("nsis", "a.exe", nsis(NAMELESS), MACHINE)).toEqual({ read: 2, sentences: [] });
    expect(namesHeld("nsis", "a.exe", nsis(NAMING), MACHINE).sentences).toEqual(["what it unpacks holds the home directory in one place"]);
    expect(namesHeld("nsis", "a.exe", Buffer.concat([Buffer.from("made on sigma-7 "), nsis(NAMELESS)]), MACHINE).sentences).toEqual(["the file itself holds the computer's name in one place"]);
  });

  it("is unknown in a Windows installer that cannot be unpacked, which is said rather than passed over", () => {
    expect(namesHeld("nsis", "a.exe", pe(0xaa64), MACHINE).sentences).toEqual(["whether it names this machine is unknown: it is not an installer NSIS made"]);
  });

  it.skipIf(process.platform === "win32")("is nothing in an AppImage whose files name none of it, and nothing is left beside it", () => {
    expect(appImage({ ...PROGRAM, "Lyonoyl Mail.desktop": "[Desktop Entry]" })).toEqual({ read: 4, sentences: [], left: ALONE });
  });

  it.skipIf(process.platform === "win32")("is found in any file an AppImage unpacks, in a file's name, and in where a link points", () => {
    const { sentences, left } = appImage(
      { ...PROGRAM, "usr/lib/loaders.cache": "/work/sigma/target/release", "usr/share/work/sigma/notes": "nothing" },
      { links: { "usr/lib/libproxy.so": "/work/sigma/lib/libproxy.so" } },
    );

    expect([...sentences].sort()).toEqual([
      "the list of its files holds the home directory in one place",
      "usr/lib/libproxy.so holds the home directory in one place",
      "usr/lib/loaders.cache holds the home directory in one place",
    ]);
    expect(left).toEqual(ALONE);
  });

  it.skipIf(process.platform === "win32")("is unknown in an AppImage that does not unpack itself whole, with the program in it, and nothing is left beside it", () => {
    const unknown = { read: 0, sentences: ["whether it names this machine is unknown: it did not unpack itself whole, with the program in it"], left: ALONE };

    expect(appImage(PROGRAM, { folder: "elsewhere" })).toEqual(unknown);
    expect(appImage({ "Lyonoyl Mail.desktop": "[Desktop Entry]" })).toEqual(unknown);
    expect(appImage(PROGRAM, { status: 1 })).toEqual(unknown);
  });

  it("never says what it found", () => {
    const control = `${CONTROL}Maintainer: sigma-7 at /work/sigma\n`;

    expect(namesHeld("deb", "a.deb", deb({ control }), MACHINE).sentences.join().toLowerCase()).not.toContain("sigma");
  });

  it("unpacks a copy of an AppImage without its mark, which Rosetta does not start a program with, and leaves the bytes it was given", () => {
    const marked = elf(0x3e, { appImage: 2 });
    const copy = unmarked(marked);

    expect([isAppImage(marked), elfProcessor(copy), [...copy.subarray(8, 11)]]).toEqual([true, "x64", [0, 0, 0]]);
    expect(copy.equals(elf(0x3e))).toBe(true);
    expect(unmarked(Buffer.from("#!/bin/sh and on")).toString()).toBe("#!/bin/sh and on");
  });
});

describe("the sums and the build's environment", () => {
  it("writes each file's digest the way shasum does, sorted by name", () => {
    const digests = new Map([
      ["lyonoyl-mail-linux-arm64.deb", "b".repeat(64)],
      ["lyonoyl-mail-linux-arm64.AppImage", "a".repeat(64)],
    ]);

    expect(sumsOf(digests)).toBe(`${"a".repeat(64)}  lyonoyl-mail-linux-arm64.AppImage\n${"b".repeat(64)}  lyonoyl-mail-linux-arm64.deb\n`);
    expect(sumsOf(new Map())).toBe("");
  });

  const nowhere = "/nonexistent/lyonoyl/signing.env";

  it("tells the compiler to write the places it read under names of their own, after any flags already set", () => {
    const built = releaseEnvironment({ RUSTFLAGS: "-C target-cpu=native  -D warnings" }, { root: "/work/tree", home: "/work/account", file: nowhere });

    expect(built.RUSTFLAGS).toBeUndefined();
    expect(built.CARGO_ENCODED_RUSTFLAGS.split("\u001f")).toEqual([
      "-C",
      "target-cpu=native",
      "-D",
      "warnings",
      "--remap-path-prefix=/work/account/.cargo=/cargo",
      "--remap-path-prefix=/work/account/.rustup=/rustup",
      "--remap-path-prefix=/work/tree=/lyonoyl",
    ]);
  });

  it("keeps a path with a space whole, and the homes of cargo and rustup where they are moved", () => {
    const built = releaseEnvironment(
      { CARGO_ENCODED_RUSTFLAGS: "-Dwarnings", CARGO_HOME: "/work/tools/cargo", RUSTUP_HOME: "/work/tools/rustup" },
      { root: "/work/my tree", home: "/work/account", file: nowhere },
    );

    expect(built.CARGO_ENCODED_RUSTFLAGS.split("\u001f")).toEqual([
      "-Dwarnings",
      "--remap-path-prefix=/work/tools/cargo=/cargo",
      "--remap-path-prefix=/work/tools/rustup=/rustup",
      "--remap-path-prefix=/work/my tree=/lyonoyl",
    ]);
  });

  it("names OpenSSL's directories, and on Windows one that cannot be a path and no file names, after any CPPFLAGS already set", () => {
    const linux = releaseEnvironment({ CPPFLAGS: "-I/opt/include" }, { root: "/work/tree", home: "/work/account", file: nowhere, system: "linux" });
    const windows = releaseEnvironment({}, { root: "C:\\work\\tree", home: "C:\\work\\account", file: nowhere, system: "win32" });

    expect(linux.CPPFLAGS).toBe('-I/opt/include -DENGINESDIR="\\"/usr/local/lib/engines-3\\"" -DMODULESDIR="\\"/usr/local/lib/ossl-modules\\""');
    expect(windows.CPPFLAGS).toBe(
      '-DENGINESDIR="\\"C:/Program Files/OpenSSL/lib/engines-3\\"" -DMODULESDIR="\\"C:/Program Files/OpenSSL/lib/ossl-modules\\"" -DOPENSSLDIR="\\"SYS$$MANAGER:[OPENSSL]\\"" -DOPENSSL_NO_FILENAMES',
    );
  });

  it("leaves the environment it was given as it was", () => {
    const given = { RUSTFLAGS: "-Dwarnings", PATH: "/usr/bin" };

    releaseEnvironment(given, { root: "/work/tree", home: "/work/account", file: nowhere });

    expect(given).toEqual({ RUSTFLAGS: "-Dwarnings", PATH: "/usr/bin" });
  });

  it("compiles in the update key's public half the identity file names, and never where its secret half is", () => {
    const folder = mkdtempSync(join(tmpdir(), "installers-identity-"));
    try {
      const file = join(folder, "signing.env");
      writeFileSync(file, "LYONOYL_UPDATE_KEY_PATH='/somewhere/update.key'\nLYONOYL_UPDATE_PUBKEY='update-key-for-a-test'\n");

      const built = releaseEnvironment({}, { root: "/work/tree", home: "/work/account", file });

      expect(built.LYONOYL_UPDATE_PUBKEY).toBe("update-key-for-a-test");
      expect(built.LYONOYL_UPDATE_KEY_PATH).toBeUndefined();
      expect(releaseEnvironment({}, { root: "/work/tree", home: "/work/account", file: nowhere }).LYONOYL_UPDATE_PUBKEY).toBeUndefined();
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });
});

describe("the folder a version is laid out in", () => {
  const made = [];
  afterEach(() => {
    for (const folder of made.splice(0)) rmSync(folder, { recursive: true, force: true });
  });
  /** A folder holding the files named, each holding its own name. */
  const aFolder = (names) => {
    const folder = mkdtempSync(join(tmpdir(), "lyonoyl-summed-"));
    made.push(folder);
    for (const name of names) writeFileSync(join(folder, name), name);
    return folder;
  };
  const digest = (text) => createHash("sha256").update(text).digest("hex");
  const seal = (folder) => join(folder, "SHA256SUMS.minisig");

  it("is publish/<version>/ at the root of the tree: files/ for the files, logs/ for the logs", () => {
    expect(versionFolders("/work/tree", "1.1.0")).toEqual({ files: join("/work/tree", "publish", "1.1.0", "files"), logs: join("/work/tree", "publish", "1.1.0", "logs") });
  });

  it("sums every file there but the sums and their seal, sorted by name, the way shasum writes them", () => {
    const folder = aFolder(["lyonoyl-mail-linux-x64.deb", "lyonoyl-mail-linux-x64.AppImage"]);
    mkdirSync(join(folder, "inside"));

    const { digests, unsealed } = summed(folder);

    expect([...digests.keys()].sort()).toEqual(["lyonoyl-mail-linux-x64.AppImage", "lyonoyl-mail-linux-x64.deb"]);
    expect(unsealed).toBe(false);
    expect(readFileSync(join(folder, "SHA256SUMS"), "utf8")).toBe(
      `${digest("lyonoyl-mail-linux-x64.AppImage")}  lyonoyl-mail-linux-x64.AppImage\n${digest("lyonoyl-mail-linux-x64.deb")}  lyonoyl-mail-linux-x64.deb\n`,
    );
  });

  it("keeps the seal over sums that did not change, so a run that makes nothing leaves a sealed release sealed", () => {
    const folder = aFolder(["lyonoyl-mail-macos-arm64.dmg"]);
    summed(folder);
    writeFileSync(seal(folder), "seal");

    expect(summed(folder).unsealed).toBe(false);
    expect(existsSync(seal(folder))).toBe(true);
    expect(readFileSync(join(folder, "SHA256SUMS"), "utf8")).not.toContain("minisig");
  });

  it("takes the seal away once a file joins the sums, rather than leave it vouching for other files", () => {
    const folder = aFolder(["lyonoyl-mail-macos-arm64.dmg"]);
    summed(folder);
    writeFileSync(seal(folder), "seal");
    writeFileSync(join(folder, "lyonoyl-mail-windows-x64-setup.exe"), "installer");

    expect(summed(folder).unsealed).toBe(true);
    expect(existsSync(seal(folder))).toBe(false);
    expect(readFileSync(join(folder, "SHA256SUMS"), "utf8")).toContain("lyonoyl-mail-windows-x64-setup.exe");
  });

  it("takes the seal away when a file it vouched for changed under the same name", () => {
    const folder = aFolder(["lyonoyl-mail-macos-arm64.dmg"]);
    summed(folder);
    writeFileSync(seal(folder), "seal");
    writeFileSync(join(folder, "lyonoyl-mail-macos-arm64.dmg"), "another build");

    expect(summed(folder).unsealed).toBe(true);
    expect(existsSync(seal(folder))).toBe(false);
  });

  it("writes empty sums for a folder with nothing in it, and has no seal to take away", () => {
    const folder = aFolder([]);

    expect(summed(folder)).toEqual({ digests: new Map(), unsealed: false });
    expect(readFileSync(join(folder, "SHA256SUMS"), "utf8")).toBe("");
  });
});
