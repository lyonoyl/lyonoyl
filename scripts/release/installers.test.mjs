import { gzipSync } from "node:zlib";
import { describe, expect, it } from "vitest";

import {
  KINDS,
  arMembers,
  asked,
  controlFields,
  debianPackage,
  elfProcessor,
  isAppImage,
  peProcessor,
  processorOf,
  productVersion,
  releaseEnvironment,
  sumsOf,
  tarFile,
  timesCarried,
  versionIn,
} from "./installers.mjs";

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

describe("the version and the processor a build is for", () => {
  it("reads the version from [workspace.package], and from nowhere else in Cargo.toml", () => {
    const toml = '[package]\nversion = "9.9.9"\n\n[workspace.package]\nedition = "2024"\nversion = "1.1.0"\n\n[workspace]\nmembers = []\n';

    expect(versionIn(toml)).toBe("1.1.0");
    expect(versionIn('[workspace.package]\nversion = "1.2.3"')).toBe("1.2.3");
    expect(versionIn('[package]\nversion = "1.1.0"\n')).toBeNull();
  });

  it("names the processor of a Rust target as Apple, Microsoft and Node do, and no other", () => {
    expect(["aarch64-unknown-linux-gnu", "x86_64-pc-windows-msvc", "aarch64-apple-darwin"].map(processorOf)).toEqual(["arm64", "x64", "arm64"]);
    expect([processorOf("i686-pc-windows-msvc"), processorOf("riscv64gc-unknown-linux-gnu"), processorOf(null)]).toEqual([null, null, null]);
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

  it("names every kind of installer by the product, the version, the system and the processor", () => {
    expect(Object.values(KINDS).map((kind) => kind.named("1.1.0", "arm64"))).toEqual([
      "lyonoyl-mail-1.1.0-macos-arm64.dmg",
      "lyonoyl-mail-1.1.0-windows-arm64-setup.exe",
      "lyonoyl-mail-1.1.0-linux-arm64.AppImage",
      "lyonoyl-mail-1.1.0-linux-arm64.deb",
    ]);
  });
});

describe("the directory a program was built in", () => {
  const home = "X:\\work\\account";

  it("is found however the program writes it: either slash, doubled, in any letter case, or in UTF-16", () => {
    for (const written of ["X:\\work\\account\\src", "x:/work/account/src", "X:\\\\work\\\\account", "X:\\WORK\\Account"]) {
      expect([written, timesCarried(Buffer.from(`before ${written} after`, "latin1"), home)]).toEqual([written, 1]);
    }
    expect(timesCarried(Buffer.from("X:\\work\\account\\src", "utf16le"), home)).toBe(1);
  });

  it("is counted once wherever it stands, and not at all where it is absent", () => {
    expect(timesCarried(Buffer.from("/work/account/a /work/account/b /lyonoyl/src", "latin1"), "/work/account")).toBe(2);
    expect(timesCarried(Buffer.from("/cargo/registry /lyonoyl/src", "latin1"), "/work/account")).toBe(0);
  });
});

describe("the sums and the build's environment", () => {
  it("writes each file's digest the way shasum does, sorted by name", () => {
    const digests = new Map([
      ["lyonoyl-mail-1.1.0-linux-arm64.deb", "b".repeat(64)],
      ["lyonoyl-mail-1.1.0-linux-arm64.AppImage", "a".repeat(64)],
    ]);

    expect(sumsOf(digests)).toBe(`${"a".repeat(64)}  lyonoyl-mail-1.1.0-linux-arm64.AppImage\n${"b".repeat(64)}  lyonoyl-mail-1.1.0-linux-arm64.deb\n`);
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
});
