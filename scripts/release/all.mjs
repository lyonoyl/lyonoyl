// The installers of Lyonoyl Mail for every system, made from a Mac, and each system's made on it.
//
//   npm run app:release:all              from a Mac: macOS here, Windows in its guest, and Linux in a container, each for arm64 and x64
//   npm run app:release:all:notes        the release itself: every one of them, laid out with the version's notes and sealed
//   npm run app:release:windows:arm64    Windows's installer for arm64, and :windows:x64 for x64
//   npm run app:release:linux:arm64      Linux's installers for arm64, and :linux:x64 for x64
//
// A command names the system, then the processor, as the macOS release commands do. On the system
// it names, it is `npm run app:release` for that processor, made here; on a Mac, it is that one build
// made the way `app:release:all` makes each. Anywhere else it is refused, with where it is made.
//
// Each build is `npm run app:release` run on its system, which asks the machine, builds, asks each
// file what it is and lays it out. A Mac gathers what each made where everything of the version is,
// `publish/<version>/`: the files in `files/`, with `SHA256SUMS` over every file there, and each
// build's log in `logs/`. It ends with a table: every file, its size, the processor it is for,
// whether it is signed, and how long its build took.
//
// What is built is the tree as it is here: every file git holds, or would hold once added, and none
// it ignores, so a build that needs a file git leaves out fails. The run names the commit and how
// many changes are not committed. One build runs at a time, and one that fails leaves the others to
// finish. A build made before from the same files, whose installers are here as it made them, is not
// made again, so a second run makes only what the first did not.
//
// Windows is the guest `docs/platforms/virtual-machines.md` builds, which SSH reaches as
// `lyonoyl-windows`, or as LYONOYL_WINDOWS_SSH names, and UTM knows as "Windows 11 ARM64", or as
// LYONOYL_WINDOWS_VM names. A guest that is off is started, and shut down again once its builds are
// done. Windows restarts on its own to finish its updates whenever it judges nobody uses it, and a
// guest reached only over SSH never seems used: a build that loses the guest is made again, once,
// when the guest answers again, and a guest still lost is waited for before the next build. Before
// each build, `scripts/dev/windows-toolchain.ps1` installs what the tree asks for that the guest has
// not got. The tree goes to `Development\lyonoyl` in the profile of the account SSH signs in as,
// where `target` is kept from one run to the next: OpenSSL alone takes a quarter of an hour to build
// there.
//
// Linux is `docker/linux-build/Dockerfile`, built for each processor, x64 under Rosetta. The tree, the
// toolchain and the build live in a volume for each, `lyonoyl-linux-arm64` and `lyonoyl-linux-x64`,
// which `docker volume rm` takes away whole.
//
// With --notes, which `app:release:all:notes` adds, the run is the release itself, and the one command
// that makes it. What the release needs is asked before anything is built: a tree that is its commit,
// since the release's tag names that commit; `notes.json`, a note for every catalogue, and
// `release.md` in `publish/<version>/`; and the update key, whose password is asked once and tried
// on a throwaway file. Once every build is made, each carrying the Google client and the update key,
// `scripts/release/update.sh` lays the release out in one run from the images the Macs' builds laid
// out, as they are: each Mac's archive, every kind of copy's manifest, and the sums over every file,
// sealed and read back as every copy reads them. Nothing is made twice: a run of `app:release:all`
// from the same commit before it leaves this one nothing to build.
//
// The Google client and the update key's public half are read from the identity file here and
// handed to each build on its standard input, so no guest and no container has them written down,
// and nothing here prints them. A build made without the key is made again once the identity file
// names one. The Mac is held awake while this runs.

import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, createReadStream, createWriteStream, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, relative, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath, pathToFileURL } from "node:url";

import { buildEnvironment, COMPILED_IN, RELEASED_IN, signsInToGoogle, updatesItself } from "../lib/build-inputs.mjs";
import { progress as track, span } from "../lib/progress.mjs";
import { KINDS, recordName, summed, SYSTEMS, UNSEALED, versionFolders, versionIn } from "./installers.mjs";
import { COPIES, notesFrom } from "./manifests.mjs";

/** Every build this makes, in the order it makes them. */
export const BUILDS = [
  { system: "macos", processor: "arm64" },
  { system: "macos", processor: "x64" },
  { system: "windows", processor: "arm64" },
  { system: "windows", processor: "x64" },
  { system: "linux", processor: "arm64" },
  { system: "linux", processor: "x64" },
];

/** Each system by the name a person reads, the kinds of installer its build makes, and where they are made. */
const SYSTEM = {
  macos: { name: "macOS", kinds: SYSTEMS.darwin.kinds, made: "on a Mac" },
  windows: { name: "Windows", kinds: SYSTEMS.win32.kinds, update: SYSTEMS.win32.update, made: "on Windows, or from a Mac in its Windows guest" },
  linux: { name: "Linux", kinds: SYSTEMS.linux.kinds, made: "on Linux, or from a Mac in a container" },
};

/** The system a machine is, in the names the builds use, by the name Node gives it. */
export const SYSTEM_OF = { darwin: "macos", win32: "windows", linux: "linux" };

/** The Windows guest: what SSH reaches it as, and the name UTM knows it by. */
const GUEST = { ssh: process.env.LYONOYL_WINDOWS_SSH || "lyonoyl-windows", vm: process.env.LYONOYL_WINDOWS_VM || "Windows 11 ARM64" };
const UTMCTL = "/Applications/UTM.app/Contents/MacOS/utmctl";

/**
 * How long the guest may take to answer once started, to answer again once it went away, and to stop
 * once told to, in seconds. Windows finishing its updates on the way down took 18 minutes alone.
 */
const STARTING = 6 * 60;
const RETURNING = 30 * 60;
const STOPPING = 5 * 60;

/**
 * What SSH is told for every connection to the guest: never to ask, to wait for a guest whose virus
 * scan, just after it starts, can hold sshd's greeting back for half a minute, and to keep a
 * connection open through a long quiet build.
 */
const SSH = ["-o", "BatchMode=yes", "-o", "ConnectTimeout=45", "-o", "ServerAliveInterval=30", "-o", "ServerAliveCountMax=20"];

/** What SSH exits with where it could not reach the guest or lost it, in place of the command's own code. */
export const SSH_LOST = 255;

/**
 * Why a step in the guest failed, from the code SSH exited with: where SSH lost the guest, that the
 * guest went away while it was `doing` the step, and otherwise `failed`, the step's own words.
 */
export function guestProblem(code, { doing, failed }) {
  return code === SSH_LOST ? `the guest stopped answering over SSH while it ${doing}, as it does when Windows restarts, shuts down, or hangs` : failed;
}

/**
 * A build in the guest, made again once where SSH lost the guest in the middle of it: `attempt` makes
 * the build, and `back` waits for the guest to answer again, answering with why it did not, or nothing.
 */
export async function madeInTheGuest(attempt, back, say) {
  const made = await attempt();
  if (!made.lost) return made;
  say("The guest stopped answering in the middle of the build: once it answers again, the build is made again\n");
  const gone = await back();
  return gone ? { problem: `${made.problem}, and ${gone}` } : attempt();
}

/** Into the tree in the guest, as the first command of each. */
const IN_TREE = "Set-Location -LiteralPath (Join-Path $env:USERPROFILE 'Development\\lyonoyl')";

/** What the guest runs, in Windows PowerShell, which is the shell SSH opens there. */
export const GUEST_RUNS = {
  // Everything of the tree but `target` goes, and the archive is unpacked in its place.
  receive: [
    "$ErrorActionPreference = 'Stop'",
    "$tree = Join-Path $env:USERPROFILE 'Development\\lyonoyl'",
    "$archive = Join-Path $env:USERPROFILE 'lyonoyl.tar'",
    "New-Item -ItemType Directory -Force -Path $tree | Out-Null",
    "Get-ChildItem -LiteralPath $tree -Force | Where-Object { $_.Name -ne 'target' } | Remove-Item -Recurse -Force",
    "tar.exe -xf $archive -C $tree",
    "$code = $LASTEXITCODE",
    "Remove-Item -LiteralPath $archive",
    "exit $code",
  ].join("; "),
  toolchain: (processor) => `${IN_TREE}; powershell -NoProfile -ExecutionPolicy Bypass -File scripts\\dev\\windows-toolchain.ps1 -For ${processor}; exit $LASTEXITCODE`,
  packages: `${IN_TREE}; npm.cmd ci --no-audit --no-fund; exit $LASTEXITCODE`,
  build: (processor) => `${IN_TREE}; node scripts\\release\\installers.mjs --${processor} --client-on-stdin; exit $LASTEXITCODE`,
  stop: "Stop-Computer -Force",
};

/** What a container runs, in the tree in its volume. */
export const CONTAINER_RUNS = {
  // Everything of the tree but `target` goes, and the archive on the standard input is unpacked in its place.
  receive: "find . -mindepth 1 -maxdepth 1 ! -name target -exec rm -rf {} + && tar -xf - --no-same-owner",
  // rustup, once; then the toolchain rust-toolchain.toml pins, where it is not there yet, and the packages.
  prepare: "{ [ -x /build/cargo/bin/rustup ] || rustup-init -y --no-modify-path --profile minimal --default-toolchain none; } && rustup toolchain install && npm ci --no-audit --no-fund",
  // Rosetta, like QEMU, starts a program for the other processor only where the padding in its ELF
  // header is zero, and an AppImage writes its mark there, so the AppImage plugin Tauri fetches for
  // linuxdeploy would not start. It is fetched first, from the address Tauri fetches it from, and its
  // mark cleared, as Tauri clears linuxdeploy's own: the mark tells a desktop the file is an AppImage,
  // and nothing in the build reads it.
  appimagePlugin: [
    'tools="$XDG_CACHE_HOME/tauri"',
    'plugin="$tools/linuxdeploy-plugin-appimage.AppImage"',
    'mkdir -p "$tools"',
    '{ [ -s "$plugin" ] || { curl -fsSLo "$plugin.part" "https://github.com/linuxdeploy/linuxdeploy-plugin-appimage/releases/download/continuous/linuxdeploy-plugin-appimage-$(uname -m).AppImage" && chmod 755 "$plugin.part" && mv "$plugin.part" "$plugin"; }; }',
    "printf '\\0\\0\\0' | dd of=\"$plugin\" bs=1 seek=8 count=3 conv=notrunc status=none",
  ].join(" && "),
};

/** The platform Docker names each processor's Linux by. */
const PLATFORM = { arm64: "linux/arm64", x64: "linux/amd64" };

/**
 * What the words a command passes ask for: every build where there are none, the one a system and a
 * processor name, or with --notes alone, the release, which is every build; or what is wrong with them.
 */
export function chosen(words) {
  if (words.includes("--notes")) {
    if (words.length === 1) return { builds: BUILDS, release: true };
    return { problem: `Not something this takes: ${words.join(" ")}. The release is every build at once, and npm run app:release:all:notes makes it.` };
  }
  if (words.length === 0) return { builds: BUILDS };
  const [system, processor, ...more] = words;
  const build = BUILDS.find((one) => one.system === system && one.processor === processor);
  if (build && more.length === 0) return { builds: [build] };
  return {
    problem: `Not something this takes: ${words.join(" ")}. A build is asked for by its own command, the system, then the processor, as npm run app:release:linux:x64, and npm run app:release:all makes every one.`,
  };
}

/**
 * Where the builds asked for are made on a machine of system `here`: one build of this system is
 * made here, by `npm run app:release`; any other is made from a Mac; and anything else is refused,
 * with where it is made.
 */
export function whereMade(builds, here) {
  if (builds.length === 1 && builds[0].system === here) return { here: builds[0] };
  if (here === "macos") return { fromTheMac: builds };
  if (builds.length === 1) return { problem: `${SYSTEM[builds[0].system].name}'s installers are made ${SYSTEM[builds[0].system].made}.` };
  return { problem: "Every system's installers are made from a Mac. On this one, npm run app:release makes its own." };
}

/**
 * Why the release of `version` cannot be made here, asked before anything is built, or null: changes
 * not committed, since the release's tag names a commit; a text of the version that is not written;
 * or no update key, without which no copy installed from the release ever takes another.
 */
export function releaseRefusal({ version, changes, missing, updates }) {
  if (changes > 0) {
    return `The tree holds ${changes} change${changes === 1 ? "" : "s"} not committed. Commit ${changes === 1 ? "it" : "them"} first: the release is made from the commit its tag names.`;
  }
  if (missing.length > 0) return `There is no ${missing.join(" and no ")} for ${version}, in publish/${version}/ at the root of the tree.`;
  if (!updates) return "The identity file names no update key, and no copy installed from a release without one ever takes another: scripts/release/make-update-key.sh makes it, once.";
  return null;
}

/** The images the release is laid out from: each Mac's, as its build laid it out, in the order the builds run. */
export const imagesOf = (builds) => builds.filter((build) => build.system === "macos").map((build) => KINDS.dmg.named(build.processor));

/** What names a tree: one digest over every file's name, whether it runs, and its digest, whatever order they come in. */
export function sourceOf(files) {
  const lines = files.map(({ name, runs, digest }) => `${runs ? "755" : "644"} ${digest} ${name}`).sort();
  return createHash("sha256").update(`${lines.join("\n")}\n`).digest("hex");
}

/** The commit a run is made from, and the changes not committed in it, in words. */
export function fromWords(commit, changes) {
  const short = commit ? `commit ${commit.slice(0, 12)}` : "a tree with no commit";
  return changes ? `${short}, with ${changes} change${changes === 1 ? "" : "s"} not committed` : short;
}

/** The files a build lays out, by name: its installers, and what a copy takes to update itself where that is not one of them. */
export function filesOf({ system, processor }) {
  const { kinds, update } = SYSTEM[system];
  return [...kinds.map((kind) => KINDS[kind].named(processor)), ...(update ? [update(processor)] : [])];
}

/** A build by the name a person reads. */
export const titleOf = ({ system, processor }) => `${SYSTEM[system].name} ${processor}`;

/**
 * Whether a build was made before from the same tree, with every file it lays out still here as it
 * made it, and with the update key compiled in or not as `updates` asks: `digestOf` answers with a
 * file's digest here, or null where there is none.
 */
export function madeBefore(record, { source, expected, digestOf, updates }) {
  if (!record || record.source !== source || !Array.isArray(record.files)) return false;
  if (Boolean(record.updates) !== Boolean(updates)) return false;
  const made = new Map(record.files.map((file) => [file.name, file.sha256]));
  return expected.every((name) => made.has(name) && digestOf(name) === made.get(name));
}

/** Whether a file is signed, in the words of the table. */
export const signedWords = (file) => (file.notarized ? "signed, notarized" : file.signed ? "signed" : "not signed");

/** The table the run ends with: a line for every file, each column as wide as its widest cell. */
export function table(rows) {
  const header = ["File", "Size", "Processor", "Signed", "Took"];
  const cells = rows.map((row) => [row.name, row.size, row.processor, row.signed, row.took]);
  const widths = header.map((title, column) => Math.max(title.length, ...cells.map((cell) => cell[column].length)));
  const line = (cell) => cell.map((text, column) => (column === 1 ? text.padStart(widths[column]) : text.padEnd(widths[column]))).join("   ").trimEnd();
  return [line(header), ...cells.map(line)].join("\n");
}

/** The root of the tree, set once this runs as a script: a test imports the functions above alone. */
let ROOT = "";
const COLOUR = /\u001b\[[0-9;]*[A-Za-z]/g;
const bold = (text) => `\u001b[1m${text}\u001b[0m`;
const red = (text) => `\u001b[31m${text}\u001b[0m`;
const megabytes = (bytes) => `${(bytes / 1_000_000).toFixed(1)} MB`;
const sha256 = (path) => createHash("sha256").update(readFileSync(path)).digest("hex");

/**
 * Runs a program, passing what it prints to `each` as it comes, with `input` on its standard input
 * where given, a string or a stream, and `env` for its environment where given, and answers with its
 * exit code.
 */
function run(command, args, { each = () => {}, input = null, env = process.env } = {}) {
  return new Promise((done) => {
    const child = spawn(command, args, { cwd: ROOT, env, stdio: [input === null ? "ignore" : "pipe", "pipe", "pipe"] });
    child.stdout.on("data", (chunk) => each(chunk.toString()));
    child.stderr.on("data", (chunk) => each(chunk.toString()));
    child.on("error", (error) => {
      each(`${command}: ${error.message}\n`);
      done(127);
    });
    child.on("close", (code, signal) => done(signal ? 1 : (code ?? 1)));
    if (input !== null) {
      child.stdin.on("error", () => {});
      if (typeof input === "string") child.stdin.end(input);
      else input.pipe(child.stdin);
    }
  });
}

/** What a short program prints, and whether it succeeded. */
function ask(command, args) {
  const asked = spawnSync(command, args, { cwd: ROOT, encoding: "utf8" });
  return { ok: asked.status === 0, out: `${asked.stdout ?? ""}`.trim() };
}

/**
 * The tree every build is made from, written out as an archive in `scratch`: every file git holds or
 * would hold once added, as it is here, and none it ignores or that is gone. With it, what names it,
 * the commit, and how many changes are not committed; or why there is none.
 */
function treeOf(scratch) {
  const listed = spawnSync("git", ["ls-files", "-z", "--cached", "--others", "--exclude-standard"], { cwd: ROOT });
  if (listed.status !== 0) return { problem: "git did not answer, so which files make the tree is unknown." };
  const names = [...new Set(`${listed.stdout}`.split("\0"))].filter((name) => name && existsSync(join(ROOT, name)) && statSync(join(ROOT, name)).isFile());
  const files = names.map((name) => ({ name, runs: (statSync(join(ROOT, name)).mode & 0o111) !== 0, digest: sha256(join(ROOT, name)) }));
  const list = join(scratch, "files");
  writeFileSync(list, `${names.join("\0")}\0`);
  // No extended attribute goes, which Linux and Windows would unpack as files of their own.
  const archive = join(scratch, "tree.tar");
  const written = spawnSync("tar", ["--no-xattrs", "--no-mac-metadata", "-cf", archive, "--null", "-T", list], { cwd: ROOT, env: { ...process.env, COPYFILE_DISABLE: "1" } });
  if (written.status !== 0) return { problem: "tar could not write the tree out." };
  const commit = ask("git", ["rev-parse", "HEAD"]);
  const changes = ask("git", ["status", "--porcelain", "--untracked-files=all"]).out.split("\n").filter(Boolean).length;
  return { source: sourceOf(files), commit: commit.ok ? commit.out : null, changes, archive };
}

/** The update key's password, asked at the terminal without showing it, or null where there is no terminal. */
function passwordAsked() {
  const asked = spawnSync("bash", ["-c", `IFS= read -rsp "The update key's password: " typed </dev/tty && printf '%s' "$typed"`], {
    cwd: ROOT,
    encoding: "utf8",
    stdio: ["ignore", "pipe", "inherit"],
  });
  process.stderr.write("\n");
  return asked.status === 0 ? asked.stdout : null;
}

/**
 * Whether the identity file's update key opens with `password`: a throwaway file in `scratch` sealed
 * with it, as the release seals. The password reaches the tool through its environment, never a
 * command line, which any process here can read.
 */
function opensTheKey(password, scratch) {
  const probe = join(scratch, "probe");
  writeFileSync(probe, "");
  const sealing = [
    ". scripts/lib/signing-identity.sh sealing >/dev/null",
    'env -u TAURI_SIGNING_PRIVATE_KEY -u TAURI_SIGNING_PRIVATE_KEY_PATH -u LYONOYL_TRIED TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$LYONOYL_TRIED" npx tauri signer sign -f "$LYONOYL_UPDATE_KEY_PATH" "$1" >/dev/null 2>&1',
  ].join(" && ");
  const tried = spawnSync("bash", ["-c", sealing, "probe", probe], { cwd: ROOT, env: { ...process.env, LYONOYL_TRIED: password }, stdio: "ignore" });
  return tried.status === 0;
}

/** A build's record among the logs, or null. */
function recordIn(logs, { system, processor }) {
  const path = join(logs, recordName(system, processor));
  try {
    return JSON.parse(readFileSync(path, "utf8"));
  } catch {
    return null;
  }
}

/**
 * Lays out what a build made on another machine, brought back into `from`: each file the build's
 * record names, checked against the digest the build wrote, then the record, with the tree it was
 * made from. Answers with what is wrong, or nothing.
 */
function gather(build, from, { files, logs, source }) {
  const record = JSON.parse(readFileSync(join(from, recordName(build.system, build.processor)), "utf8"));
  const problems = [];
  for (const name of filesOf(build)) {
    const file = record.files?.find((one) => one.name === name);
    if (!file) problems.push(`the build's record names no ${name}`);
    else if (!existsSync(join(from, name))) problems.push(`${name} was not brought back`);
    else if (sha256(join(from, name)) !== file.sha256) problems.push(`${name} came back with another digest than the build wrote`);
  }
  if (problems.length) return problems;
  for (const name of filesOf(build)) copyFileSync(join(from, name), join(files, name));
  writeFileSync(join(logs, recordName(build.system, build.processor)), `${JSON.stringify({ ...record, ...source }, null, 2)}\n`);
  return [];
}

/** The release of one processor here: `npm run app:release` itself, which lays out what it made in the folder. */
async function onTheMac({ processor }, { relay }) {
  const status = await run(process.execPath, ["scripts/release/installers.mjs", `--${processor}`], { each: relay });
  return status === 0 ? { from: null } : { problem: "the release failed: its last lines are above, and in its log" };
}

/** UTM's command line, asked about or told to act on the guest. */
const utm = (...args) => ask(UTMCTL, args);

/** The guest, started where it is off, once it answers over SSH within `within` seconds: whether this started it, or why it is not there. */
async function guestUp({ say, within = STARTING }) {
  if (!existsSync(UTMCTL)) return { problem: "UTM's command line is not where UTM puts it, in /Applications/UTM.app" };
  if (/^hostname (.*)$/m.exec(ask("ssh", ["-G", GUEST.ssh]).out)?.[1] === GUEST.ssh) {
    return { problem: `SSH has no entry for ${GUEST.ssh}: docs/platforms/virtual-machines.md, step 6, says what to add` };
  }
  const status = utm("status", GUEST.vm);
  if (!status.ok) return { problem: `UTM has no virtual machine named ${GUEST.vm}: LYONOYL_WINDOWS_VM names it, where it has another name` };
  let startedHere = false;
  if (status.out !== "started") {
    say(`Starting ${GUEST.vm}\n`);
    // UTM starts the machine even where macOS keeps it from hiding its own window, and then answers
    // with an error and a failing code, so whether it started is what SSH answers below.
    utm("start", "--hide", GUEST.vm);
    startedHere = true;
  }
  const until = Date.now() + within * 1000;
  while (Date.now() < until) {
    // SSH takes the first value it is given for an option, so this one stands before the others.
    if ((await run("ssh", ["-o", "ConnectTimeout=15", ...SSH, GUEST.ssh, "exit 0"])) === 0) return { startedHere };
    await sleep(5000);
  }
  return { problem: `${GUEST.vm} did not answer over SSH within ${span(within)}`, startedHere };
}

/** The guest, shut down and waited for: what is wrong, or nothing. Windows is told over SSH, or by UTM where SSH does not reach it. */
async function guestDown({ say }) {
  say(`Shutting ${GUEST.vm} down\n`);
  if ((await run("ssh", [...SSH, GUEST.ssh, GUEST_RUNS.stop])) !== 0) utm("stop", "--request", GUEST.vm);
  const until = Date.now() + STOPPING * 1000;
  while (Date.now() < until) {
    if (utm("status", GUEST.vm).out === "stopped") return null;
    await sleep(5000);
  }
  return `${GUEST.vm} is still running ${span(STOPPING)} after it was told to shut down`;
}

/** The release of one processor in the Windows guest, and what it made brought back into a folder of `scratch`. */
async function inTheGuest({ processor }, { version, archive, client, scratch, relay, say, done }) {
  const guest = (command, options) => run("ssh", [...SSH, GUEST.ssh, command], options);
  // A step that fails says why in its own words, unless SSH lost the guest, which is said instead.
  const failed = (code, doing, problem) => ({ problem: guestProblem(code, { doing, failed: problem }), lost: code === SSH_LOST });
  if (!done.has("tree")) {
    say("The tree, sent to the guest\n");
    if ((await run("scp", ["-q", ...SSH, archive, `${GUEST.ssh}:lyonoyl.tar`], { each: relay })) !== 0) return { problem: "the tree could not be sent to the guest" };
    const unpacked = await guest(GUEST_RUNS.receive, { each: relay });
    if (unpacked !== 0) return failed(unpacked, "unpacked the tree", "the guest could not unpack the tree");
    done.add("tree");
  }
  say(`What a build for ${processor} needs, installed where the guest has not got it\n`);
  const ready = await guest(GUEST_RUNS.toolchain(processor), { each: relay });
  if (ready !== 0) return failed(ready, `checked what a build for ${processor} needs`, `the guest has not got what a build for ${processor} needs, and could not install it`);
  if (!done.has("packages")) {
    say("The packages package-lock.json names\n");
    const installed = await guest(GUEST_RUNS.packages, { each: relay });
    if (installed !== 0) return failed(installed, "installed the packages", "npm ci failed in the guest");
    done.add("packages");
  }
  say("The release\n");
  const built = await guest(GUEST_RUNS.build(processor), { each: relay, input: client });
  if (built !== 0) return failed(built, "built", "the release failed: its last lines are above, and in its log");

  const from = mkdtempSync(join(scratch, `windows-${processor}-`));
  const made = `${GUEST.ssh}:Development/lyonoyl/publish/${version}`;
  const bring = (path) => run("scp", ["-q", ...SSH, `${made}/${path}`, from], { each: relay });
  if ((await bring(`logs/${recordName("windows", processor)}`)) !== 0) return { problem: "the build's record could not be brought back" };
  for (const name of filesOf({ system: "windows", processor })) {
    if ((await bring(`files/${name}`)) !== 0) return { problem: `${name} could not be brought back` };
  }
  return { from };
}

/** The release of one processor in a container, and what it made brought back into a folder of `scratch`. */
async function inAContainer({ processor }, { version, archive, client, scratch, relay, say }) {
  const platform = PLATFORM[processor];
  const image = `lyonoyl-linux-build:${processor}`;
  const volume = `lyonoyl-linux-${processor}`;
  const inside = (args, options = {}) =>
    run("docker", ["run", "--rm", ...(options.input ? ["-i"] : []), "--platform", platform, "-v", `${volume}:/build`, image, ...args], options);
  say("The image, built where it has changed\n");
  if ((await run("docker", ["build", "--quiet", "--platform", platform, "-t", image, "docker/linux-build"], { each: relay })) !== 0) return { problem: "the image could not be built" };
  if ((await run("docker", ["volume", "create", volume])) !== 0) return { problem: `Docker could not make the volume ${volume}` };
  say("The tree, sent into the volume\n");
  if ((await inside(["bash", "-c", CONTAINER_RUNS.receive], { each: relay, input: createReadStream(archive) })) !== 0) return { problem: "the container could not unpack the tree" };
  say("The toolchain rust-toolchain.toml pins, and the packages package-lock.json names\n");
  if ((await inside(["bash", "-c", CONTAINER_RUNS.prepare], { each: relay })) !== 0) return { problem: "the container could not install the toolchain or the packages" };
  say("The AppImage plugin, its mark cleared for Rosetta to start it\n");
  if ((await inside(["bash", "-c", CONTAINER_RUNS.appimagePlugin], { each: relay })) !== 0) return { problem: "the container could not fetch the AppImage plugin or clear its mark" };
  say("The release\n");
  if ((await inside(["node", "scripts/release/installers.mjs", "--client-on-stdin"], { each: relay, input: client })) !== 0) {
    return { problem: "the release failed: its last lines are above, and in its log" };
  }

  // A container that never runs, made for its volume alone, which `docker cp` copies out of.
  const from = mkdtempSync(join(scratch, `linux-${processor}-`));
  const holder = ask("docker", ["create", "--platform", platform, "-v", `${volume}:/build`, image]);
  if (!holder.ok) return { problem: "Docker could not make a container to bring the files out of" };
  try {
    const made = `/build/tree/publish/${version}`;
    for (const path of [`logs/${recordName("linux", processor)}`, ...filesOf({ system: "linux", processor }).map((name) => `files/${name}`)]) {
      if (!ask("docker", ["cp", `${holder.out}:${made}/${path}`, from]).ok) return { problem: `${path} could not be brought out of the container` };
    }
  } finally {
    ask("docker", ["rm", holder.out]);
  }
  return { from };
}

async function main() {
  // The update key's password, taken out of the environment before anything else runs, as
  // scripts/release/update.sh takes it: left there, every build below would inherit it.
  const handed = process.env.LYONOYL_UPDATE_KEY_PASSWORD ?? "";
  delete process.env.LYONOYL_UPDATE_KEY_PASSWORD;
  ROOT = resolve(fileURLToPath(new URL("../..", import.meta.url)));
  const terminal = process.stdout;
  const wanted = chosen(process.argv.slice(2));
  if (wanted.problem) {
    console.error(red(wanted.problem));
    return 2;
  }
  const where = whereMade(wanted.builds, SYSTEM_OF[process.platform]);
  if (where.problem) {
    console.error(red(where.problem));
    return 1;
  }
  // A build of this system is `npm run app:release` for its processor, which says everything itself.
  if (where.here) {
    const made = spawnSync(process.execPath, ["scripts/release/installers.mjs", `--${where.here.processor}`], { cwd: ROOT, stdio: "inherit" });
    return made.status ?? 1;
  }
  const version = versionIn(readFileSync(join(ROOT, "Cargo.toml"), "utf8"));
  if (!version) {
    console.error(red("Cargo.toml names no version under [workspace.package], so there is nothing to call these builds."));
    return 1;
  }
  // Every installer of a release signs people in to Google, so a run without the client is refused
  // before anything is built. Its two lines, and the update key's where the identity file names it,
  // go to each build's standard input, and nowhere else.
  const environment = buildEnvironment(process.env, undefined, RELEASED_IN);
  if (!signsInToGoogle(environment)) {
    console.error(red(`The identity file holds no ${COMPILED_IN.join(" or ")}, and every installer of a release signs people in to Google: scripts/release/macos.sh says where the file is.`));
    return 1;
  }
  const updates = updatesItself(environment);
  const client = RELEASED_IN.filter((name) => environment[name]).map((name) => `${name}=${environment[name]}\n`).join("");

  // What the release needs, asked before anything is built rather than found missing after an hour of
  // builds: the tree its tag names, the notes, the update key and its password.
  const notes = join("publish", version, "notes.json");
  if (wanted.release) {
    const refusal = releaseRefusal({
      version,
      changes: ask("git", ["status", "--porcelain"]).out.split("\n").filter(Boolean).length,
      missing: ["notes.json", "release.md"].filter((name) => !existsSync(join(ROOT, "publish", version, name))),
      updates,
    });
    if (refusal) {
      console.error(red(refusal));
      return 1;
    }
    // Read as the release reads them, a note under the name of every catalogue the window has.
    const languages = readdirSync(join(ROOT, "src", "shared", "i18n", "locales"))
      .filter((file) => file.endsWith(".json"))
      .map((file) => file.slice(0, -".json".length))
      .sort();
    let written;
    try {
      written = JSON.parse(readFileSync(join(ROOT, notes), "utf8"));
    } catch {
      console.error(red(`The notes are not JSON: ${notes}`));
      return 1;
    }
    const read = notesFrom(written, languages);
    if (read.problem) {
      console.error(red(`${read.problem} ${notes}`));
      return 1;
    }
    // What the identity file names for sealing, which says itself what is missing.
    if (spawnSync("bash", ["-c", ". scripts/lib/signing-identity.sh sealing"], { cwd: ROOT, stdio: ["ignore", "ignore", "inherit"] }).status !== 0) return 1;
  }

  const scratch = mkdtempSync(join(tmpdir(), "lyonoyl-installers-"));
  try {
    let password = null;
    if (wanted.release) {
      password = handed || passwordAsked();
      if (password === null) {
        console.error(red("There is no terminal to ask for the update key's password at, and LYONOYL_UPDATE_KEY_PASSWORD is not set."));
        return 1;
      }
      if (!opensTheKey(password, scratch)) {
        console.error(red("The update key does not open with that password, so nothing was built."));
        return 1;
      }
    }
    const tree = treeOf(scratch);
    if (tree.problem) {
      console.error(red(tree.problem));
      return 1;
    }
    const { files, logs } = versionFolders(ROOT, version);
    mkdirSync(files, { recursive: true });
    mkdirSync(logs, { recursive: true });
    // A seal a release made over this version's sums, which a build laid out now may take away.
    const sealed = existsSync(join(files, "SHA256SUMS.minisig"));
    spawn("caffeinate", ["-is", "-w", String(process.pid)], { stdio: "ignore" }).unref();

    const before = [];
    const todo = [];
    for (const build of wanted.builds) {
      const record = recordIn(logs, build);
      const digestOf = (name) => (existsSync(join(files, name)) ? sha256(join(files, name)) : null);
      if (madeBefore(record, { source: tree.source, expected: filesOf(build), digestOf, updates })) before.push({ build, record });
      else todo.push(build);
    }

    terminal.write(`${bold(`Lyonoyl Mail ${version}`)}, from ${fromWords(tree.commit, tree.changes)}: ${wanted.builds.map(titleOf).join(", ")}\n`);
    if (before.length) terminal.write(`Made before from this tree, and here as it made them: ${before.map(({ build }) => titleOf(build)).join(", ")}\n`);

    let log = null;
    const copy = (text) => log?.write(text.replace(COLOUR, "").replaceAll("\r", ""));
    const shown = { write: (text) => terminal.write(text), isTTY: terminal.isTTY, columns: terminal.columns };
    const LAID_OUT = "The release, laid out with its notes";
    const steps = track("installers-all", "Build", [...todo.map(titleOf), ...(wanted.release ? [LAID_OUT] : [])], { root: ROOT, out: shown, copy });
    const relay = (text) => steps.relay(text);
    const say = (text) => steps.relay(`${bold(text.replace(/\n$/, ""))}\n`);

    const results = new Map(before.map(({ build, record }) => [build, { record, took: "made before" }]));
    const done = new Set();
    let guest = null;
    for (const [index, build] of todo.entries()) {
      steps.step(titleOf(build));
      const logPath = join(logs, `${build.system}-${build.processor}.log`);
      log = createWriteStream(logPath);
      // What an earlier build of this one left goes first, so a build that fails leaves none of it: on a
      // Mac, the archive a release made from the image this build replaces as well.
      for (const name of filesOf(build)) rmSync(join(files, name), { force: true });
      if (build.system === "macos") rmSync(join(files, COPIES.macos.named(build.processor)), { force: true });
      rmSync(join(logs, recordName(build.system, build.processor)), { force: true });
      let began = Date.now();
      let made;
      try {
        if (build.system === "macos") {
          made = await onTheMac(build, { relay });
        } else if (build.system === "windows") {
          // The guest, reached once and again wherever it went away, keeps whether this started it, so
          // that it is shut down at the end however often it came back.
          const reach = async (within) => {
            const up = await guestUp({ say, within });
            guest = { ...up, startedHere: Boolean(guest?.startedHere || up.startedHere) };
            return guest.problem ?? null;
          };
          if (!guest) await reach(STARTING);
          else if (guest.lost) {
            say(`${GUEST.vm} stopped answering in the build before, so it is waited for again\n`);
            await reach(RETURNING);
          }
          began = Date.now();
          const attempt = () => inTheGuest(build, { version, archive: tree.archive, client, scratch, relay, say, done });
          made = guest.problem ? { problem: guest.problem } : await madeInTheGuest(attempt, () => reach(RETURNING), say);
          if (made.lost) guest.lost = true;
        } else if (!ask("docker", ["info"]).ok) {
          made = { problem: "Docker does not answer: open Docker Desktop, then run this again" };
        } else {
          made = await inAContainer(build, { version, archive: tree.archive, client, scratch, relay, say });
        }
        const source = { source: tree.source, commit: tree.commit, changes: tree.changes };
        if (!made.problem && made.from) {
          const problems = gather(build, made.from, { files, logs, source });
          if (problems.length) made = { problem: problems.join("; ") };
        } else if (!made.problem) {
          const record = recordIn(logs, build);
          if (!record) made = { problem: "the release kept no record of what it made" };
          else writeFileSync(join(logs, recordName(build.system, build.processor)), `${JSON.stringify({ ...record, ...source }, null, 2)}\n`);
        }
      } catch (error) {
        made = { problem: error.message };
      }
      const took = span(Math.round((Date.now() - began) / 1000));
      if (made.problem) {
        steps.failed();
        relay(red(`${titleOf(build)} failed after ${took}: ${made.problem}\n`));
        results.set(build, { problem: made.problem, took, log: relative(ROOT, logPath) });
      } else {
        results.set(build, { record: recordIn(logs, build), took });
      }
      summed(files);
      // The guest goes back to how it was found once its last build is done.
      if (build.system === "windows" && guest?.startedHere && !todo.slice(index + 1).some((later) => later.system === "windows")) {
        const left = await guestDown({ say });
        if (left) relay(red(`${left}\n`));
      }
      await new Promise((closed) => log.end(closed));
      log = null;
    }
    // The release, laid out once every build is made, each carrying the Google client and the update
    // key: from the images the Macs' builds laid out, as they are, in one run with one seal.
    let laidOut = null;
    const unready = wanted.builds.filter((build) => {
      const result = results.get(build);
      return result.problem || !result.record?.google || !result.record?.updates;
    });
    if (wanted.release && unready.length === 0) {
      steps.step(LAID_OUT);
      log = createWriteStream(join(logs, "release.log"));
      const images = imagesOf(wanted.builds).map((name) => join(files, name));
      const status = await run("bash", ["scripts/release/update.sh", "--notes", notes, ...images], {
        each: relay,
        env: { ...process.env, LYONOYL_UPDATE_KEY_PASSWORD: password },
      });
      laidOut = status === 0;
      if (!laidOut) steps.failed();
      await new Promise((closed) => log.end(closed));
      log = null;
    } else if (wanted.release) {
      laidOut = false;
    }
    const failed = [...results.values()].filter((result) => result.problem).length;
    steps.end(failed || laidOut === false ? 1 : 0);

    const rows = [];
    const missing = [];
    const keyless = [];
    for (const build of wanted.builds) {
      const result = results.get(build);
      if (result.problem) continue;
      if (!result.record.google) missing.push(titleOf(build));
      if (updates && !result.record.updates) keyless.push(titleOf(build));
      for (const file of result.record.files) {
        rows.push({ name: file.name, size: megabytes(file.bytes), processor: build.processor, signed: signedWords(file), took: result.took });
      }
    }
    terminal.write(`\n${bold("Summary")}\n\n`);
    if (rows.length) terminal.write(`${table(rows)}\n\n`);
    for (const build of wanted.builds) {
      const result = results.get(build);
      if (result.problem) terminal.write(`${red(`✗ ${titleOf(build)} failed after ${result.took}: ${result.problem}.`)} Its log: ${result.log}\n`);
    }
    for (const title of missing) terminal.write(`${red(`✗ ${title} does not carry the Google client, so it signs nobody in to Google.`)}\n`);
    for (const title of keyless) terminal.write(`${red(`✗ ${title} does not carry the update key, so a copy installed from it never updates itself.`)}\n`);
    if (!updates) terminal.write("No update key: the identity file names none, so no copy installed from these looks for updates.\n");
    const covered = summed(files).digests.size;
    terminal.write(`\n${relative(ROOT, files)}/, with SHA256SUMS for ${covered} file${covered === 1 ? "" : "s"}, and each build's log in ${relative(ROOT, logs)}/\n`);
    if (sealed && !existsSync(join(files, "SHA256SUMS.minisig"))) terminal.write(`${UNSEALED}\n`);
    if (laidOut) {
      terminal.write(`\n${bold(`The release of ${version} is laid out`)}: files/ and release.md for GitHub, manifest/ for the site, in ${relative(ROOT, join(ROOT, "publish", version))}/, and above it what goes where, in which order.\n`);
    } else if (wanted.release && unready.length) {
      terminal.write(`${red("✗ Nothing was laid out: the release needs every build, each carrying the Google client and the update key.")}\n`);
    } else if (wanted.release) {
      terminal.write(`${red("✗ The release could not be laid out: its last lines are above.")} Its log: ${relative(ROOT, join(logs, "release.log"))}\n`);
    }
    return failed || missing.length || keyless.length || laidOut === false ? 1 : 0;
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  process.exit(await main());
}
