import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { gzipSync } from "node:zlib";
import { afterEach, describe, expect, it, vi } from "vitest";

import { checkTraces, homeForms, thisMac, thisMachine, timesCarried, tracesIn } from "./traces.mjs";

const TRACES = resolve("scripts/release/traces.mjs");

const folders = [];
afterEach(() => {
  while (folders.length) rmSync(folders.pop(), { recursive: true, force: true });
});

function folder() {
  const made = mkdtempSync(join(tmpdir(), "traces-"));
  folders.push(made);
  return made;
}

const latin1 = (text) => Buffer.from(text, "latin1");
const utf16le = (text) => Buffer.from(text, "utf16le");
const utf16be = (text) => Buffer.from(text, "utf16le").swap16();
const account = (texts) => [{ what: "the account's name", texts, word: true }];

describe("the directory a program was built in", () => {
  const home = "X:\\work\\account";

  it("is found however the program writes it: either slash, doubled, in any letter case, or in UTF-16", () => {
    for (const written of ["X:\\work\\account\\src", "x:/work/account/src", "X:\\\\work\\\\account", "X:\\WORK\\Account"]) {
      expect([written, timesCarried(latin1(`before ${written} after`), home)]).toEqual([written, 1]);
    }
    expect(timesCarried(utf16le("X:\\work\\account\\src"), home)).toBe(1);
  });

  it("is counted once wherever it stands, and not at all where it is absent", () => {
    expect(timesCarried(latin1("/work/account/a /work/account/b /lyonoyl/src"), "/work/account")).toBe(2);
    expect(timesCarried(latin1("/cargo/registry /lyonoyl/src"), "/work/account")).toBe(0);
  });

  it("is found as an alias writes it, with colons, and with nothing before it", () => {
    expect(timesCarried(latin1("Lyonoyl Mail:work:account:target:rw.0.dmg"), "/work/account")).toBe(1);
    expect(timesCarried(latin1("kwork/account/target/rw.0.dmg"), "/work/account")).toBe(1);
  });

  it("is found in UTF-16 with its high byte first, as an alias's names and a property list's text are written", () => {
    expect(timesCarried(utf16be("/work/account/target"), "/work/account")).toBe(1);
  });

  it("is counted once in UTF-16, though Latin letters read the other way round from one byte before", () => {
    expect([timesCarried(utf16le("a /work/account b"), "/work/account"), timesCarried(utf16be("a /work/account b"), "/work/account")]).toEqual([1, 1]);
  });

  it("is looked for with its separator when it is one folder, so that a stylesheet's :root is not it", () => {
    expect(homeForms("/root")).toEqual(["/root"]);
    expect(timesCarried(latin1(":root { color: black } root"), "/root")).toBe(0);
    expect(timesCarried(latin1("/root/.cargo"), "/root")).toBe(1);
  });

  it("is written in no way where it is no folder, rather than found at every slash", () => {
    expect([homeForms("/"), homeForms(""), homeForms("C:\\")]).toEqual([[], [], []]);
    expect(timesCarried(latin1("/usr/lib/libc.so"), "/")).toBe(0);
  });

  it("is written in four ways that every other way holds, where it has two folders or more", () => {
    expect(homeForms("C:\\work\\account\\")).toEqual(["work/account", "work\\account", "work\\\\account", "work:account"]);
  });
});

describe("a name looked for", () => {
  it("is found as a word of its own, at either end of the bytes as well, in any letter case", () => {
    expect(tracesIn(latin1("sigma made this, by SIGMA, for sigma"), account(["sigma"]))).toEqual([{ what: "the account's name", times: 3 }]);
  });

  it("is not found inside a longer word", () => {
    expect(tracesIn(latin1("sigmas asigma sigma9 9sigma"), account(["sigma"]))).toEqual([]);
  });

  it("is found as a word of its own in UTF-16 either way round, and not inside a longer one", () => {
    expect(tracesIn(utf16le("by sigma."), account(["sigma"]))).toEqual([{ what: "the account's name", times: 1 }]);
    expect(tracesIn(utf16be("by sigma."), account(["sigma"]))).toEqual([{ what: "the account's name", times: 1 }]);
    expect(tracesIn(Buffer.concat([utf16le("sigmas"), utf16be("asigma")]), account(["sigma"]))).toEqual([]);
  });

  it("is found beside a mark whose bytes, read the other way round, would be a digit", () => {
    expect(tracesIn(utf16be("\u2030sigma."), account(["sigma"]))).toEqual([{ what: "the account's name", times: 1 }]);
  });

  it("is not looked for when it has fewer than five letters, which stand as a word somewhere by chance in what a release is read for", () => {
    expect(tracesIn(latin1("zeta zeta"), account(["zeta"]))).toEqual([]);
    expect(tracesIn(latin1("kappa kappa"), account(["kappa"]))).toEqual([{ what: "the account's name", times: 2 }]);
  });

  it("is counted once in a place two of its texts find", () => {
    const network = [{ what: "the Mac's name on the network", texts: ["Sigma-Ordrins-Mac", "Sigma-Ordrins-Mac.local"], word: true }];

    expect(tracesIn(latin1("built on Sigma-Ordrins-Mac.local"), network)).toEqual([{ what: "the Mac's name on the network", times: 1 }]);
  });

  it("is not looked for when the system gave none", () => {
    expect(tracesIn(latin1("anything at all"), account(["", undefined]))).toEqual([]);
  });

  it("is not looked for as bytes when the bytes are none", () => {
    expect(tracesIn(latin1("anything at all"), [{ what: "the Mac's hardware identifier", bytes: [Buffer.alloc(0)] }])).toEqual([]);
  });
});

describe("what names this Mac", () => {
  const STARTUP = "00000000-0000-4000-8000-000000000001";
  const DATA = "00000000-0000-4000-8000-000000000002";
  const HARDWARE = "00000000-0000-4000-8000-000000000003";
  const answers = {
    "diskutil info -plist /": `<dict>\n\t<key>VolumeUUID</key>\n\t<string>${STARTUP}</string>\n</dict>`,
    "diskutil info -plist /System/Volumes/Data": `<dict>\n\t<key>VolumeUUID</key>\n\t<string>${DATA}</string>\n</dict>`,
    "ioreg -rd1 -c IOPlatformExpertDevice": `  "IOPlatformUUID" = "${HARDWARE}"\n  "IOPlatformSerialNumber" = "0000000000"\n`,
    "scutil --get ComputerName": "Sigma Ordrin's Mac\n",
    "scutil --get LocalHostName": "Sigma-Ordrins-Mac\n",
  };
  const asked = (command, args) => answers[[command, ...args].join(" ")] ?? "";
  const mac = thisMac({ run: asked, home: "/work/sigma", account: "sigma", host: "Sigma-Ordrins-Mac.local" });

  it("is what the system says of it when asked", () => {
    expect(mac.map(({ what, texts }) => [what, texts])).toEqual([
      ["the home directory", ["work/sigma", "work\\sigma", "work\\\\sigma", "work:sigma"]],
      ["the account's name", ["sigma"]],
      ["the computer's name", ["Sigma Ordrin's Mac"]],
      ["the Mac's name on the network", ["Sigma-Ordrins-Mac", "Sigma-Ordrins-Mac.local"]],
      ["the startup volume's identifier", [STARTUP]],
      ["the data volume's identifier", [DATA]],
      ["the Mac's hardware identifier", [HARDWARE]],
      ["the Mac's serial number", ["0000000000"]],
    ]);
  });

  it("finds an identifier written as text in any letter case, and as the sixteen bytes it is", () => {
    const written = Buffer.concat([latin1(`volume ${DATA.toUpperCase()} `), Buffer.from(HARDWARE.replaceAll("-", ""), "hex")]);

    expect(tracesIn(written, mac)).toEqual([
      { what: "the data volume's identifier", times: 1 },
      { what: "the Mac's hardware identifier", times: 1 },
    ]);
  });

  it("leaves a trace the system cannot answer for without anything to look for", () => {
    const silent = thisMac({ run: () => "", home: "/work/sigma", account: "sigma", host: "" });

    expect(silent.filter(({ texts }) => texts?.some(Boolean)).map(({ what }) => what)).toEqual(["the home directory", "the account's name"]);
    expect(tracesIn(latin1("anything at all"), silent)).toEqual([]);
  });

  it("finds the serial number as a word of its own, and not inside a longer run of letters and digits", () => {
    expect(tracesIn(latin1("serial 0000000000, and 00000000000 and A0000000000"), mac)).toEqual([{ what: "the Mac's serial number", times: 1 }]);
  });

  it("finds the host name the system gives where the Mac's own name is too short to be looked for alone", () => {
    const short = thisMac({ run: (command, args) => (args.includes("LocalHostName") ? "Zeta\n" : ""), home: "/work/sigma", account: "sigma", host: "Zeta.local" });

    expect(tracesIn(latin1("zeta, and built on zeta.local"), short)).toEqual([{ what: "the Mac's name on the network", times: 1 }]);
  });

  it("takes nothing for an identifier that is not one", () => {
    const odd = thisMac({ run: (command, args) => (args.includes("/") ? "<key>VolumeUUID</key><string>12</string>" : ""), home: "/work/sigma", account: "sigma", host: "" });

    expect(odd.find(({ what }) => what === "the startup volume's identifier")).toEqual({ what: "the startup volume's identifier" });
  });
});

describe("what names a Windows or a Linux machine", () => {
  const looked = (machine) => machine.filter(({ texts }) => texts.length > 0).map(({ what, texts }) => [what, texts]);

  it("is the home directory, and a name with anything but letters in it, the computer's without its network too", () => {
    expect(looked(thisMachine({ home: "/work/sigma", account: "sigma7", host: "sigma-7.example.com" }))).toEqual([
      ["the home directory", homeForms("/work/sigma")],
      ["the account's name", ["sigma7"]],
      ["the computer's name", ["sigma-7.example.com", "sigma-7"]],
    ]);
  });

  it("is only the home directory where the names are words, which other people's licenses and libraries hold", () => {
    const machine = thisMachine({ home: "X:\\work\\sigma", account: "sigma", host: "DESKTOP" });

    expect(looked(machine)).toEqual([["the home directory", homeForms("X:\\work\\sigma")]]);
    expect(tracesIn(latin1("Copyright Sigma, for the desktop"), machine)).toEqual([]);
    expect(tracesIn(latin1("X:\\work\\sigma\\target"), machine)).toEqual([{ what: "the home directory", times: 1 }]);
  });

  it("takes a letter of any alphabet for a letter", () => {
    expect(looked(thisMachine({ home: "/", account: "\u03c3\u03b9\u03b3\u03bc\u03b1", host: "\u03c3\u03af\u03b3\u03bc\u03b1-7" }))).toEqual([["the computer's name", ["\u03c3\u03af\u03b3\u03bc\u03b1-7", "\u03c3\u03af\u03b3\u03bc\u03b1-7"]]]);
  });

  it("is not a home of one folder, as root's is on every Linux and in its libraries, nor none at all", () => {
    for (const home of ["/root", "/", ""]) expect(looked(thisMachine({ home, account: "root", host: "localhost" }))).toEqual([]);
  });

  it("is asked of the machine this runs on where nothing else is given", () => {
    expect(thisMachine()[0]).toEqual({ what: "the home directory", texts: thisMachine({ home: homedir() })[0].texts });
  });
});

describe("the check run on what the release made", () => {
  // A Mac of the test's own, so that what is found is known to the letter: its home holds its
  // account's name, as a home does.
  const MAC = [
    { what: "the home directory", texts: homeForms("/work/sigma") },
    { what: "the account's name", texts: ["sigma"], word: true },
  ];

  /** What `checkTraces` answered, and what it said, line by line. */
  function check(made, sectors) {
    const said = { out: [], error: [] };
    const out = vi.spyOn(console, "log").mockImplementation((line) => said.out.push(line));
    const error = vi.spyOn(console, "error").mockImplementation((line) => said.error.push(line));
    try {
      return { status: checkTraces(made, sectors, MAC), ...said };
    } finally {
      out.mockRestore();
      error.mockRestore();
    }
  }

  /** A volume holding `files`, by their paths from it. */
  function volume(files) {
    const root = folder();
    for (const [path, bytes] of Object.entries(files)) {
      mkdirSync(join(root, path, ".."), { recursive: true });
      writeFileSync(join(root, path), bytes);
    }
    return root;
  }

  it("says how much it read, and answers 0, where nothing names the Mac", () => {
    const sectors = join(folder(), "volume.cdr");
    writeFileSync(sectors, "every block of the volume");

    expect(check(volume({ ".DS_Store": "a layout", "Lyonoyl Mail.app/Contents/Info.plist": "a bundle" }), sectors)).toEqual({
      status: 0,
      out: ["nothing in 2 files and every sector of their volume names this Mac or whoever built on it"],
      error: [],
    });
  });

  it("names each file that holds any of it, what and how many times, and answers 1", () => {
    const root = volume({ ".DS_Store": "/work/sigma/target and :work:sigma:target", "Lyonoyl Mail.app/Contents/MacOS/program": "made by sigma.", ".background/picture.tiff": "a picture" });

    expect(check(root)).toEqual({
      status: 1,
      out: [],
      error: [
        "What the release made names the Mac it was built on, or whoever built it there.",
        "  .DS_Store holds the home directory in 2 places, the account's name in 2 places.",
        "  Lyonoyl Mail.app/Contents/MacOS/program holds the account's name in one place.",
      ],
    });
  });

  it("never says what it found", () => {
    const { status, error } = check(volume({ ".DS_Store": "/work/sigma by sigma" }));

    expect(status).toBe(1);
    expect(error.join("\n").toLowerCase()).not.toContain("sigma");
  });

  it("names what the sectors hold past what the files hold", () => {
    const sectors = join(folder(), "volume.cdr");
    writeFileSync(sectors, "work/sigma, and a block given up that still holds work/sigma");

    expect(check(volume({ ".DS_Store": "work/sigma" }), sectors).error.slice(1)).toEqual([
      "  .DS_Store holds the home directory in one place, the account's name in one place.",
      "  The volume's sectors hold the home directory in one place, the account's name in one place past what its files hold.",
    ]);
  });

  it("counts what every file holds before it says the sectors hold more", () => {
    const sectors = join(folder(), "volume.cdr");
    writeFileSync(sectors, "/work/sigma and /work/sigma");
    const { status, error } = check(volume({ ".DS_Store": "/work/sigma", "notes.txt": "/work/sigma" }), sectors);

    expect([status, error.length]).toEqual([1, 3]);
    expect(error.join()).not.toContain("sectors");
  });

  it("reads where a link points", () => {
    const root = volume({});
    symlinkSync("/work/sigma/target", join(root, "Applications"));

    expect(check(root).error.slice(1)).toEqual(["  Applications holds the home directory in one place, the account's name in one place."]);
  });

  it("reads a gzipped file as what it unpacks to, and names it", () => {
    const archive = join(folder(), "lyonoyl-mail-macos-arm64.app.tar.gz");
    writeFileSync(archive, gzipSync(Buffer.from("an entry owned by sigma\0")));

    expect(check(archive).error.slice(1)).toEqual(["  lyonoyl-mail-macos-arm64.app.tar.gz holds the account's name in one place."]);
  });

  it("says a file it read whole holds nothing, by its name", () => {
    const archive = join(folder(), "lyonoyl-mail-macos-arm64.app.tar.gz");
    writeFileSync(archive, gzipSync(Buffer.from("an entry owned by 0")));

    expect(check(archive).out).toEqual(["nothing in lyonoyl-mail-macos-arm64.app.tar.gz names this Mac or whoever built on it"]);
  });
});

describe("the check run from the command line", () => {
  const run = (...words) => spawnSync(process.execPath, [TRACES, ...words], { encoding: "utf8", cwd: tmpdir() });

  it("looks for this Mac's own home, and exits 1 where a file holds it", () => {
    // Written only into a file of the test's own, which it removes.
    const root = folder();
    writeFileSync(join(root, ".DS_Store"), homeForms(homedir())[0]);
    const answer = run(root);

    expect([answer.status, answer.stderr.split("\n")[1]]).toEqual([1, expect.stringMatching(/^ {2}\.DS_Store holds the home directory in one place/)]);
  });

  it("exits 0 where nothing names this Mac", () => {
    const root = folder();
    writeFileSync(join(root, ".DS_Store"), "a layout");

    expect(run(root).status).toBe(0);
  });

  it("exits 2 when it is not told what to read", () => {
    expect(run().status).toBe(2);
  });
});
