import { spawn, spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { devNull, tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";

import { BUILDS, CONTAINER_RUNS, GUEST_RUNS, SSH_LOST, chosen, filesOf, fromWords, guestProblem, imagesOf, madeBefore, madeInTheGuest, releaseRefusal, signedWords, sourceOf, table, titleOf, whereMade } from "./all.mjs";

const names = (builds) => builds.map(titleOf);
const build = (system, processor) => BUILDS.find((one) => one.system === system && one.processor === processor);

describe("which builds a command asks for", () => {
  it("makes every system for both processors where nothing is named", () => {
    expect(names(chosen([]).builds)).toEqual(["macOS arm64", "macOS x64", "Windows arm64", "Windows x64", "Linux arm64", "Linux x64"]);
  });

  it("makes the one build a system and a processor name", () => {
    expect(names(chosen(["windows", "x64"]).builds)).toEqual(["Windows x64"]);
    expect(names(chosen(["linux", "arm64"]).builds)).toEqual(["Linux arm64"]);
  });

  it("refuses a system alone, a processor it does not build for, a word too many, and a build written as one word", () => {
    for (const words of [["windows"], ["windows", "x86"], ["windows", "x64", "linux"], ["linux-x64"], ["x64", "windows"]]) {
      expect([words, chosen(words).builds]).toEqual([words, undefined]);
    }
    expect(chosen(["linux-x64"]).problem).toBe(
      "Not something this takes: linux-x64. A build is asked for by its own command, the system, then the processor, as npm run app:release:linux:x64, and npm run app:release:all makes every one.",
    );
  });
});

describe("the release, asked for with --notes", () => {
  it("is every build, for every system and both processors", () => {
    const asked = chosen(["--notes"]);
    expect(names(asked.builds)).toEqual(["macOS arm64", "macOS x64", "Windows arm64", "Windows x64", "Linux arm64", "Linux x64"]);
    expect(asked.release).toBe(true);
  });

  it("is not what every build without the notes asks for, which lays nothing out", () => {
    expect(chosen([]).release).toBeUndefined();
    expect(chosen(["linux", "x64"]).release).toBeUndefined();
  });

  it("refuses the notes beside a build named, before or after it, and the notes twice", () => {
    for (const words of [["--notes", "linux", "x64"], ["linux", "x64", "--notes"], ["--notes", "--notes"]]) {
      expect([words, chosen(words).builds]).toEqual([words, undefined]);
    }
    expect(chosen(["linux", "x64", "--notes"]).problem).toBe(
      "Not something this takes: linux x64 --notes. The release is every build at once, and npm run app:release:all:notes makes it.",
    );
  });
});

describe("what the release needs before anything is built", () => {
  const ready = { version: "1.2.0", changes: 0, missing: [], updates: true };

  it("is nothing more where the tree is its commit, the notes are written and the update key is named", () => {
    expect(releaseRefusal(ready)).toBeNull();
  });

  it("refuses changes not committed, one or several, since the release's tag names a commit", () => {
    expect(releaseRefusal({ ...ready, changes: 1 })).toBe(
      "The tree holds 1 change not committed. Commit it first: the release is made from the commit its tag names.",
    );
    expect(releaseRefusal({ ...ready, changes: 3 })).toBe(
      "The tree holds 3 changes not committed. Commit them first: the release is made from the commit its tag names.",
    );
  });

  it("refuses a text of the version that is not written, naming each and where it goes", () => {
    expect(releaseRefusal({ ...ready, missing: ["release.md"] })).toBe("There is no release.md for 1.2.0, in publish/1.2.0/ at the root of the tree.");
    expect(releaseRefusal({ ...ready, missing: ["notes.json", "release.md"] })).toBe(
      "There is no notes.json and no release.md for 1.2.0, in publish/1.2.0/ at the root of the tree.",
    );
  });

  it("refuses a release without the update key, which no copy installed from it could ever leave", () => {
    expect(releaseRefusal({ ...ready, updates: false })).toMatch(/^The identity file names no update key/);
  });

  it("names the changes first, since nothing else can be judged in a tree that is not its commit", () => {
    expect(releaseRefusal({ version: "1.2.0", changes: 2, missing: ["notes.json"], updates: false })).toMatch(/^The tree holds 2 changes not committed/);
  });
});

describe("the images the release is laid out from", () => {
  it("is each Mac's image, as its build laid it out, in the order the builds run", () => {
    expect(imagesOf(BUILDS)).toEqual(["lyonoyl-mail-macos-arm64.dmg", "lyonoyl-mail-macos-x64.dmg"]);
  });

  it("is none where no Mac is built", () => {
    expect(imagesOf([build("windows", "arm64"), build("linux", "x64")])).toEqual([]);
  });
});

describe("where the builds asked for are made", () => {
  it("makes one build of this machine's own system here, whatever the system", () => {
    expect(whereMade([build("windows", "x64")], "windows")).toEqual({ here: build("windows", "x64") });
    expect(whereMade([build("linux", "arm64")], "linux")).toEqual({ here: build("linux", "arm64") });
    expect(whereMade([build("macos", "x64")], "macos")).toEqual({ here: build("macos", "x64") });
  });

  it("makes another system's build, and every build, from a Mac", () => {
    expect(whereMade([build("windows", "x64")], "macos")).toEqual({ fromTheMac: [build("windows", "x64")] });
    expect(whereMade(BUILDS, "macos")).toEqual({ fromTheMac: BUILDS });
  });

  it("refuses another system's build anywhere but a Mac, and says where it is made", () => {
    expect(whereMade([build("linux", "x64")], "windows").problem).toBe("Linux's installers are made on Linux, or from a Mac in a container.");
    expect(whereMade([build("windows", "arm64")], "linux").problem).toBe("Windows's installers are made on Windows, or from a Mac in its Windows guest.");
    expect(whereMade([build("macos", "arm64")], "windows").problem).toBe("macOS's installers are made on a Mac.");
  });

  it("refuses every build anywhere but a Mac, and on a system it does not know", () => {
    expect(whereMade(BUILDS, "linux").problem).toBe("Every system's installers are made from a Mac. On this one, npm run app:release makes its own.");
    expect(whereMade([build("linux", "x64")], undefined).problem).toBe("Linux's installers are made on Linux, or from a Mac in a container.");
  });
});

describe("what names the tree a build is made from", () => {
  const files = [
    { name: "Cargo.toml", runs: false, digest: "a".repeat(64) },
    { name: "scripts/release/all.mjs", runs: false, digest: "b".repeat(64) },
    { name: "scripts/checks/preflight.sh", runs: true, digest: "c".repeat(64) },
  ];

  it("is the same digest whatever order the files come in", () => {
    expect(sourceOf([...files].reverse())).toBe(sourceOf(files));
    expect(sourceOf(files)).toMatch(/^[0-9a-f]{64}$/);
  });

  it("changes with a file's content, its name, whether it runs, and a file added or gone", () => {
    const before = sourceOf(files);
    const changed = [
      [{ ...files[0], digest: "d".repeat(64) }, files[1], files[2]],
      [{ ...files[0], name: "Cargo.lock" }, files[1], files[2]],
      [files[0], files[1], { ...files[2], runs: false }],
      [...files, { name: "README.md", runs: false, digest: "e".repeat(64) }],
      files.slice(1),
    ];

    expect(changed.map(sourceOf).filter((source) => source === before)).toEqual([]);
    expect(new Set(changed.map(sourceOf)).size).toBe(changed.length);
  });

  it("says the commit, and how many changes are not committed in it", () => {
    const commit = "0123456789abcdef0123456789abcdef01234567";

    expect(fromWords(commit, 0)).toBe("commit 0123456789ab");
    expect(fromWords(commit, 1)).toBe("commit 0123456789ab, with 1 change not committed");
    expect(fromWords(commit, 12)).toBe("commit 0123456789ab, with 12 changes not committed");
    expect(fromWords(null, 3)).toBe("a tree with no commit, with 3 changes not committed");
  });
});

describe("what a build lays out, and whether it is there already", () => {
  const record = (files, source = "0123") => ({ source, files: files.map(([name, sha256]) => ({ name, sha256 })) });
  const here = (digests) => (name) => digests[name] ?? null;
  const expected = filesOf({ system: "linux", processor: "x64" });

  it("names each system's files by the system and the processor, and not the version", () => {
    expect(filesOf({ system: "macos", processor: "arm64" })).toEqual(["lyonoyl-mail-macos-arm64.dmg"]);
    expect(filesOf({ system: "windows", processor: "x64" })).toEqual(["lyonoyl-mail-windows-x64-setup.exe", "lyonoyl-mail-windows-x64.exe.gz"]);
    expect(expected).toEqual(["lyonoyl-mail-linux-x64.AppImage", "lyonoyl-mail-linux-x64.deb"]);
  });

  it("is not made again where it was made from the same tree and every file is here as it made it", () => {
    const made = record([
      [expected[0], "a"],
      [expected[1], "b"],
    ]);

    expect(madeBefore(made, { source: "0123", expected, digestOf: here({ [expected[0]]: "a", [expected[1]]: "b" }) })).toBe(true);
  });

  it("is made again from another tree, or where a file is gone, changed, or not in its record", () => {
    const made = record([
      [expected[0], "a"],
      [expected[1], "b"],
    ]);
    const both = here({ [expected[0]]: "a", [expected[1]]: "b" });

    expect(madeBefore(made, { source: "4567", expected, digestOf: both })).toBe(false);
    expect(madeBefore(made, { source: "0123", expected, digestOf: here({ [expected[0]]: "a" }) })).toBe(false);
    expect(madeBefore(made, { source: "0123", expected, digestOf: here({ [expected[0]]: "a", [expected[1]]: "c" }) })).toBe(false);
    expect(madeBefore(record([[expected[0], "a"]]), { source: "0123", expected, digestOf: both })).toBe(false);
  });

  it("is made again where the update key is named now and the build was made without it, and the other way round", () => {
    const files = [
      [expected[0], "a"],
      [expected[1], "b"],
    ];
    const both = here({ [expected[0]]: "a", [expected[1]]: "b" });

    expect(madeBefore({ ...record(files), updates: true }, { source: "0123", expected, digestOf: both, updates: true })).toBe(true);
    expect(madeBefore({ ...record(files), updates: false }, { source: "0123", expected, digestOf: both, updates: true })).toBe(false);
    expect(madeBefore(record(files), { source: "0123", expected, digestOf: both, updates: true })).toBe(false);
    expect(madeBefore({ ...record(files), updates: true }, { source: "0123", expected, digestOf: both, updates: false })).toBe(false);
  });

  it("is made where there is no record, or one that lists no files", () => {
    expect(madeBefore(null, { source: "0123", expected, digestOf: () => "a" })).toBe(false);
    expect(madeBefore({ source: "0123" }, { source: "0123", expected, digestOf: () => "a" })).toBe(false);
  });
});

describe("the table the run ends with", () => {
  it("says whether a file is signed, and whether Apple notarized it", () => {
    expect([signedWords({ signed: true, notarized: true }), signedWords({ signed: true, notarized: false }), signedWords({ signed: false })]).toEqual([
      "signed, notarized",
      "signed",
      "not signed",
    ]);
  });

  it("lines every column up under its heading, the sizes to the right, with nothing after the last", () => {
    const rows = [
      { name: "lyonoyl-mail-macos-arm64.dmg", size: "21.4 MB", processor: "arm64", signed: "signed, notarized", took: "12 min" },
      { name: "lyonoyl-mail-linux-x64.deb", size: "9.8 MB", processor: "x64", signed: "not signed", took: "made before" },
    ];

    expect(table(rows).split("\n")).toEqual([
      "File                              Size   Processor   Signed              Took",
      "lyonoyl-mail-macos-arm64.dmg   21.4 MB   arm64       signed, notarized   12 min",
      "lyonoyl-mail-linux-x64.deb      9.8 MB   x64         not signed          made before",
    ]);
  });
});

describe("why a step in the guest failed", () => {
  const step = { doing: "built", failed: "the release failed: its last lines are above, and in its log" };

  it("says the guest went away, and what it was doing, where SSH lost it", () => {
    expect(guestProblem(SSH_LOST, step)).toBe("the guest stopped answering over SSH while it built, as it does when Windows restarts, shuts down, or hangs");
  });

  it("keeps the step's own words where the command ran in the guest and failed, whatever its code", () => {
    for (const code of [1, 2, 101, 127, 254]) expect([code, guestProblem(code, step)]).toEqual([code, step.failed]);
  });

  it("is the code SSH exits with where the far side closes the connection, as a guest that restarts does", async () => {
    // A server that takes the connection and closes it before any greeting, asked by SSH with no
    // configuration of this machine's, so nothing but SSH itself answers.
    const server = createServer((socket) => socket.destroy());
    await new Promise((listening) => server.listen(0, "127.0.0.1", listening));
    const options = ["-F", devNull, "-o", "BatchMode=yes", "-o", "ConnectTimeout=5", "-o", `UserKnownHostsFile=${devNull}`, "-p", String(server.address().port)];
    const code = await new Promise((done) => spawn("ssh", [...options, "127.0.0.1", "exit 0"], { stdio: "ignore" }).on("close", done));
    server.close();
    expect(code).toBe(SSH_LOST);
  });
});

describe("a build in the guest that loses the guest", () => {
  const lost = { problem: guestProblem(SSH_LOST, { doing: "built", failed: "" }), lost: true };
  const made = { from: "the folder it was brought back to" };
  const gone = "Windows 11 ARM64 did not answer over SSH within 30 min";

  /** Answers each attempt in turn from `answers`, and the wait with `cameBack`, counting both and what is said. */
  const fakes = (answers, cameBack = null) => {
    const calls = { attempts: 0, waits: 0, said: 0 };
    return {
      calls,
      attempt: async () => answers[calls.attempts++],
      back: async () => {
        calls.waits++;
        return cameBack;
      },
      say: () => calls.said++,
    };
  };

  it("is made once, with no wait, where the guest stays", async () => {
    const fake = fakes([made]);
    expect(await madeInTheGuest(fake.attempt, fake.back, fake.say)).toEqual(made);
    expect(fake.calls).toEqual({ attempts: 1, waits: 0, said: 0 });
  });

  it("is not made again where the build itself failed in a guest that stayed", async () => {
    const failed = { problem: "the release failed: its last lines are above, and in its log" };
    const fake = fakes([failed, made]);
    expect(await madeInTheGuest(fake.attempt, fake.back, fake.say)).toEqual(failed);
    expect(fake.calls).toEqual({ attempts: 1, waits: 0, said: 0 });
  });

  it("is made again, once, after waiting for the guest to answer again", async () => {
    const fake = fakes([lost, made]);
    expect(await madeInTheGuest(fake.attempt, fake.back, fake.say)).toEqual(made);
    expect(fake.calls).toEqual({ attempts: 2, waits: 1, said: 1 });
  });

  it("is not made a third time where the guest goes away again", async () => {
    const fake = fakes([lost, lost, made]);
    expect(await madeInTheGuest(fake.attempt, fake.back, fake.say)).toEqual(lost);
    expect(fake.calls).toEqual({ attempts: 2, waits: 1, said: 1 });
  });

  it("says why the build stopped and why the guest did not come back, and is not made again", async () => {
    const fake = fakes([lost, made], gone);
    expect(await madeInTheGuest(fake.attempt, fake.back, fake.say)).toEqual({ problem: `${lost.problem}, and ${gone}` });
    expect(fake.calls).toEqual({ attempts: 1, waits: 1, said: 1 });
  });
});

describe("what runs in the guest and in a container", () => {
  it("keeps the build already there when the tree is sent again", () => {
    expect(GUEST_RUNS.receive).toContain("Where-Object { $_.Name -ne 'target' }");
    expect(CONTAINER_RUNS.receive).toMatch(/^find \. -mindepth 1 -maxdepth 1 ! -name target -exec rm -rf \{\} \+ && tar -xf - /);
  });

  it("asks the release for the processor named, with the Google client on its standard input rather than on its command line", () => {
    expect(GUEST_RUNS.build("x64")).toContain("node scripts\\release\\installers.mjs --x64 --client-on-stdin");
    expect(GUEST_RUNS.toolchain("x64")).toContain("windows-toolchain.ps1 -For x64");
    expect(Object.values(GUEST_RUNS).map((run) => (typeof run === "function" ? run("x64") : run)).join(" ")).not.toMatch(/LYONOYL_GOOGLE|LYONOYL_UPDATE/);
  });

  it("names the guest account's folder through its profile, never by a path", () => {
    const commands = [GUEST_RUNS.receive, GUEST_RUNS.packages, GUEST_RUNS.build("arm64"), GUEST_RUNS.toolchain("arm64")];

    expect(commands.join(" ")).not.toMatch(/[A-Za-z]:\\Users/);
    expect(commands.map((command) => command.includes("$env:USERPROFILE"))).toEqual([true, true, true, true]);
  });
});

describe.skipIf(process.platform === "win32")("the AppImage plugin, made ready for Rosetta to start", () => {
  const MARKED = Buffer.from([0x7f, 0x45, 0x4c, 0x46, 2, 1, 1, 0, 0x41, 0x49, 2, 0, 0, 0, 0, 0, 0x2a, 0x2a]);
  let folder = null;

  afterEach(() => {
    if (folder) rmSync(folder, { recursive: true, force: true });
    folder = null;
  });

  /** Runs the step with a cache of its own and a stand-in for curl that fetches or fails, and answers with what it left. */
  function ready({ there = null, curl = "fetches" } = {}) {
    folder = mkdtempSync(join(tmpdir(), "lyonoyl-plugin-"));
    const plugin = join(folder, "cache", "tauri", "linuxdeploy-plugin-appimage.AppImage");
    if (there) {
      mkdirSync(join(folder, "cache", "tauri"), { recursive: true });
      writeFileSync(plugin, there);
    }
    // The stand-in writes down the address it was asked for and, where it fetches, writes an AppImage with its mark.
    mkdirSync(join(folder, "bin"));
    writeFileSync(join(folder, "marked"), MARKED);
    const fake = curl === "fetches" ? `printf '%s' "$3" > "$ASKED"; cp "$MARKED" "$2"` : "exit 22";
    writeFileSync(join(folder, "bin", "curl"), `#!/bin/sh\n${fake}\n`);
    chmodSync(join(folder, "bin", "curl"), 0o755);
    const ran = spawnSync("bash", ["-c", CONTAINER_RUNS.appimagePlugin], {
      env: { PATH: `${join(folder, "bin")}:/usr/bin:/bin`, XDG_CACHE_HOME: join(folder, "cache"), ASKED: join(folder, "asked"), MARKED: join(folder, "marked") },
    });
    const asked = existsSync(join(folder, "asked")) ? readFileSync(join(folder, "asked"), "utf8") : null;
    const left = existsSync(plugin) ? readFileSync(plugin) : null;
    return { status: ran.status, plugin: left, asked, runs: left !== null && spawnSync("test", ["-x", plugin]).status === 0 };
  }

  it("fetches the plugin for this machine's processor where it is missing, and clears its mark and nothing else", () => {
    const { status, plugin, asked, runs } = ready();
    const machine = spawnSync("uname", ["-m"], { encoding: "utf8" }).stdout.trim();

    expect(status).toBe(0);
    expect(asked).toBe(`https://github.com/linuxdeploy/linuxdeploy-plugin-appimage/releases/download/continuous/linuxdeploy-plugin-appimage-${machine}.AppImage`);
    expect([...plugin]).toEqual([...MARKED.subarray(0, 8), 0, 0, 0, ...MARKED.subarray(11)]);
    expect(runs).toBe(true);
  });

  it("fetches nothing where the plugin is there, and clears the mark of the one there", () => {
    const { status, plugin, asked } = ready({ there: MARKED });

    expect([status, asked]).toEqual([0, null]);
    expect([...plugin]).toEqual([...MARKED.subarray(0, 8), 0, 0, 0, ...MARKED.subarray(11)]);
  });

  it("fails where the plugin cannot be fetched, and leaves no plugin behind for the build to take", () => {
    const { status, plugin } = ready({ curl: "fails" });

    expect(status).not.toBe(0);
    expect(plugin).toBeNull();
  });
});
