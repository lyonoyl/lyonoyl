// The installers of Lyonoyl Mail, made on the system this runs on.
//
//   npm run app:release          the installers for this system and this machine's processor
//   npm run app:release:tests    the same, with the Rust tests run here first
//
// On macOS it is the disk image `scripts/release/macos.sh` signs and notarizes, for this Mac's kind;
// on Windows the `-setup.exe` installer; on Linux the `.AppImage` and the `.deb`. Whoever has the
// source makes them on the system they are for, with nothing but this tree and the tools the machine
// check names: a Windows machine makes Windows's, a Linux machine Linux's.
//
// Before it builds, it asks the machine for every tool a build needs, through
// `scripts/checks/machine.mjs`, which names what is missing and how to get it. After, it asks each
// file what it is rather than taking the build's word: the version and the processor read from the
// file itself, and the program inside, which must not carry the directory it was built in. Then it
// lays the files out in `target/installers/<version>/`, named `lyonoyl-mail-<version>-<system>-
// <processor>` as every file of a release is, beside `SHA256SUMS`, and keeps the whole of what it
// printed in `logs/` there.
//
// The Rust tests are asked for because code behind a `cfg` for Windows or for Linux is compiled
// nowhere else: the preflight runs on macOS, where that code does not exist. On macOS the release
// runs the preflight, every test included, so they are not run a second time there.

import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, createWriteStream, existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { connect } from "node:net";
import { homedir } from "node:os";
import { join, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { gunzipSync } from "node:zlib";

import { buildEnvironment, COMPILED_IN, signsInToGoogle } from "../lib/build-inputs.mjs";
import { progress as track, span } from "../lib/progress.mjs";

/** The systems this makes installers on, as Node names them, and what each makes. */
export const SYSTEMS = {
  darwin: { name: "macos", kinds: ["dmg"] },
  win32: { name: "windows", kinds: ["nsis"], program: "lyonoyl.exe" },
  linux: { name: "linux", kinds: ["appimage", "deb"], program: "lyonoyl" },
};

/** Each kind of installer: the folder the bundler writes it to, how its name ends, and the name it is laid out under. */
export const KINDS = {
  dmg: { folder: "dmg", ends: ".dmg", named: (version, processor) => `lyonoyl-mail-${version}-macos-${processor}.dmg` },
  nsis: { folder: "nsis", ends: "-setup.exe", named: (version, processor) => `lyonoyl-mail-${version}-windows-${processor}-setup.exe` },
  appimage: { folder: "appimage", ends: ".AppImage", named: (version, processor) => `lyonoyl-mail-${version}-linux-${processor}.AppImage` },
  deb: { folder: "deb", ends: ".deb", named: (version, processor) => `lyonoyl-mail-${version}-linux-${processor}.deb` },
};

/** Debian's name for each processor, which a `.deb` says it is for. */
const DEBIAN = { arm64: "arm64", x64: "amd64" };

/** The name a `.deb` of this application installs under, the product's name as the bundler writes it. */
const PACKAGE = "lyonoyl-mail";

/** The files a folder of installers holds besides them. */
const SUMS = "SHA256SUMS";

/** How many files the sums cover, in words. */
const covering = (count) => (count === 1 ? "the one file" : count === 2 ? "both files" : `all ${count} files`);

/** The version the tree builds, from `[workspace.package]` in `Cargo.toml`. */
export function versionIn(cargoToml) {
  const section = /^\[workspace\.package\]\s*$([\s\S]*?)(?=^\[|(?![\s\S]))/m.exec(cargoToml)?.[1] ?? "";
  return /^version\s*=\s*"([^"]+)"\s*$/m.exec(section)?.[1] ?? null;
}

/** The processor a Rust target is for, in the names Apple, Microsoft and Node use: arm64 or x64. */
export function processorOf(triple) {
  if (/^aarch64-/.test(triple ?? "")) return "arm64";
  if (/^x86_64-/.test(triple ?? "")) return "x64";
  return null;
}

/** The processor an ELF file holds code for, read from its header, or null when it is not one. */
export function elfProcessor(bytes) {
  if (bytes.length < 20 || bytes.readUInt32BE(0) !== 0x7f454c46) return null;
  const machine = bytes[5] === 2 ? bytes.readUInt16BE(18) : bytes.readUInt16LE(18);
  return { 0xb7: "arm64", 0x3e: "x64" }[machine] ?? `machine ${machine}`;
}

/** The processor a Windows program holds code for, read from its header, or null when it is not one. */
export function peProcessor(bytes) {
  if (bytes.length < 64 || bytes.toString("latin1", 0, 2) !== "MZ") return null;
  const at = bytes.readUInt32LE(0x3c);
  if (at + 6 > bytes.length || bytes.toString("latin1", at, at + 4) !== "PE\0\0") return null;
  const machine = bytes.readUInt16LE(at + 4);
  return { 0xaa64: "arm64", 0x8664: "x64", 0x14c: "x86" }[machine] ?? `machine ${machine}`;
}

/**
 * The product version a Windows program's version resource names, or null. The resource writes its
 * keys and values in UTF-16, each key ended by a null and padded with nulls to a four-byte boundary
 * before its value, so the value is read after the key and whatever nulls follow it.
 */
export function productVersion(bytes) {
  const key = Buffer.from("ProductVersion\0", "utf16le");
  for (let at = bytes.indexOf(key); at >= 0; at = bytes.indexOf(key, at + 2)) {
    let start = at + key.length;
    while (start + 1 < bytes.length && bytes[start] === 0 && bytes[start + 1] === 0) start += 2;
    let end = start;
    while (end + 1 < bytes.length && !(bytes[end] === 0 && bytes[end + 1] === 0)) end += 2;
    const value = bytes.toString("utf16le", start, end);
    if (/^\d+(\.\d+){1,3}$/.test(value)) return value;
  }
  return null;
}

/** Whether a file is an AppImage of the second type, which every current tool makes: `AI` and 2 after the ELF magic. */
export function isAppImage(bytes) {
  return elfProcessor(bytes) !== null && bytes.length > 10 && bytes.toString("latin1", 8, 10) === "AI" && bytes[10] === 2;
}

/** The members of an `ar` archive, which a `.deb` is, or null when it is not one. */
export function arMembers(bytes) {
  if (bytes.length < 8 || bytes.toString("latin1", 0, 8) !== "!<arch>\n") return null;
  const members = [];
  for (let at = 8; at + 60 <= bytes.length; ) {
    const name = bytes.toString("latin1", at, at + 16).trim().replace(/\/$/, "");
    const size = Number(bytes.toString("latin1", at + 48, at + 58).trim());
    if (!Number.isInteger(size) || size < 0 || at + 60 + size > bytes.length) return null;
    members.push({ name, bytes: bytes.subarray(at + 60, at + 60 + size) });
    at += 60 + size + (size % 2);
  }
  return members;
}

/** A file in a tar archive by its path, with or without `./` in front, or null. */
export function tarFile(bytes, wanted) {
  const text = (from, to) => bytes.toString("latin1", from, to).replace(/\0[\s\S]*$/, "");
  for (let at = 0; at + 512 <= bytes.length; ) {
    if (bytes.subarray(at, at + 512).every((byte) => byte === 0)) return null;
    const prefix = text(at + 345, at + 500);
    const name = `${prefix ? `${prefix}/` : ""}${text(at, at + 100)}`;
    const size = parseInt(text(at + 124, at + 136).trim() || "0", 8);
    if (!Number.isInteger(size)) return null;
    if (name.replace(/^\.\//, "") === wanted) return bytes.subarray(at + 512, at + 512 + size);
    at += 512 + Math.ceil(size / 512) * 512;
  }
  return null;
}

/** The fields of a Debian control file, by name. */
export function controlFields(text) {
  const fields = {};
  for (const line of text.split(/\r?\n/)) {
    const match = /^([A-Za-z][A-Za-z0-9-]*):\s*(.*)$/.exec(line);
    if (match) fields[match[1]] = match[2].trim();
  }
  return fields;
}

/** A tar archive inside a `.deb`, unpacked, or null where it is compressed in a way read only by `dpkg-deb`. */
function unpacked(member) {
  if (member.name.endsWith(".tar")) return member.bytes;
  if (member.name.endsWith(".tar.gz")) return gunzipSync(member.bytes);
  return null;
}

/** What a `.deb` says it is—its fields—and the program it installs, or null where this cannot read it. */
export function debianPackage(bytes) {
  const members = arMembers(bytes);
  const control = members?.find((member) => member.name.startsWith("control.tar"));
  const data = members?.find((member) => member.name.startsWith("data.tar"));
  const controlTar = control && unpacked(control);
  if (!controlTar) return null;
  const file = tarFile(controlTar, "control");
  if (!file) return null;
  const dataTar = data && unpacked(data);
  return { fields: controlFields(file.toString("utf8")), program: dataTar ? tarFile(dataTar, "usr/bin/lyonoyl") : null };
}

/** How many times a file holds `home`, as written either way round, in any letter case, and in UTF-16. */
export function timesCarried(bytes, home) {
  const text = bytes.toString("latin1").toLowerCase();
  const forms = new Set([home, home.replaceAll("\\", "/"), home.replaceAll("\\", "\\\\")].map((form) => form.toLowerCase()));
  let count = 0;
  for (const form of forms) {
    for (const written of [form, Buffer.from(form, "utf16le").toString("latin1")]) {
      for (let at = text.indexOf(written); at >= 0; at = text.indexOf(written, at + written.length)) count += 1;
    }
  }
  return count;
}

/** `SHA256SUMS` for the files named, as `shasum -a 256` writes it, sorted by name. */
export function sumsOf(digests) {
  return [...digests.entries()]
    .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
    .map(([name, digest]) => `${digest}  ${name}\n`)
    .join("");
}

/**
 * Where the OpenSSL built into the program looks for an engine or a module named without a path,
 * which nothing in Lyonoyl Mail asks it to load: the directories a default build of OpenSSL names on
 * each system, which only an administrator can write to. Left to itself, OpenSSL's build names the
 * folder it was built in, under the home directory of whoever built it.
 *
 * Windows takes two more. The directory OpenSSL reads a configuration file from is the name
 * openssl-src gives it there, `SYS$MANAGER:[OPENSSL]`, which cannot be a path on Windows, so no file
 * is read from it: given alone, OpenSSL's build puts the folder it was built in before it. nmake reads
 * `$$` as one `$`. And the compiler there writes the whole path of every header a file includes into
 * the file name OpenSSL keeps beside an error, so OpenSSL keeps none.
 */
const OPENSSL_PLACES = {
  win32: {
    engines: "C:/Program Files/OpenSSL/lib/engines-3",
    modules: "C:/Program Files/OpenSSL/lib/ossl-modules",
    more: ['-DOPENSSLDIR="\\"SYS$$MANAGER:[OPENSSL]\\""', "-DOPENSSL_NO_FILENAMES"],
  },
  elsewhere: { engines: "/usr/local/lib/engines-3", modules: "/usr/local/lib/ossl-modules", more: [] },
};

/**
 * The environment the release is built in: the build's own, with what the identity file holds for
 * it, and the compiler told to write the places it read the source from under names of their own
 * rather than the home directory they are in, as `scripts/release/macos.sh` tells it. The flags go
 * through `CARGO_ENCODED_RUSTFLAGS`, which keeps a path with a space in it whole. OpenSSL's directories
 * go through `CPPFLAGS`, which its makefiles put after their own definitions, so the compiler keeps
 * these. `file` is the identity file, where another than the developer's own is read, and `system`
 * the one the build is for.
 */
export function releaseEnvironment(environment, { root, home, file, system = process.platform }) {
  const built = buildEnvironment(environment, file);
  const before = environment.CARGO_ENCODED_RUSTFLAGS
    ? environment.CARGO_ENCODED_RUSTFLAGS.split("\u001f")
    : (environment.RUSTFLAGS ?? "").split(/\s+/).filter(Boolean);
  const cargo = environment.CARGO_HOME ?? join(home, ".cargo");
  const rustup = environment.RUSTUP_HOME ?? join(home, ".rustup");
  const flags = [
    ...before,
    `--remap-path-prefix=${cargo}=/cargo`,
    `--remap-path-prefix=${rustup}=/rustup`,
    `--remap-path-prefix=${root}=/lyonoyl`,
  ];
  const places = OPENSSL_PLACES[system] ?? OPENSSL_PLACES.elsewhere;
  const defines = [`-DENGINESDIR="\\"${places.engines}\\""`, `-DMODULESDIR="\\"${places.modules}\\""`, ...places.more];
  const { RUSTFLAGS, ...rest } = built;
  return { ...rest, CARGO_ENCODED_RUSTFLAGS: flags.join("\u001f"), CPPFLAGS: [environment.CPPFLAGS, ...defines].filter(Boolean).join(" ") };
}

/** The root of the tree, set once this runs as a script: a test imports the functions above alone. */
let ROOT = "";
const COLOUR = /\u001b\[[0-9;]*[A-Za-z]/g;
const bold = (text) => `\u001b[1m${text}\u001b[0m`;
const red = (text) => `\u001b[31m${text}\u001b[0m`;
const green = (text) => `\u001b[32m${text}\u001b[0m`;
const megabytes = (bytes) => `${(bytes / 1_000_000).toFixed(1)} MB`;

/** Runs a program, passing what it prints to `each`, and answers with its exit code. */
function run(command, args, { env = process.env, each = (text) => process.stdout.write(text) } = {}) {
  return new Promise((done) => {
    const child = spawn(command, args, { cwd: ROOT, env, shell: process.platform === "win32" });
    child.stdout.on("data", (chunk) => each(chunk.toString()));
    child.stderr.on("data", (chunk) => each(chunk.toString()));
    child.on("error", (error) => {
      each(`${command}: ${error.message}\n`);
      done(127);
    });
    child.on("close", (code, signal) => done(signal ? 1 : (code ?? 1)));
  });
}

/** Whether something answers on a port of this machine within a third of a second. */
function answers(port) {
  return new Promise((done) => {
    const socket = connect({ host: "127.0.0.1", port });
    const end = (answer) => {
      socket.destroy();
      done(answer);
    };
    socket.setTimeout(300, () => end(false));
    socket.on("connect", () => end(true));
    socket.on("error", () => end(false));
  });
}

const sha256 = (path) => createHash("sha256").update(readFileSync(path)).digest("hex");

/** The installers this run made, found where the bundler writes each kind, newer than `since`. */
function made(bundles, kind, version, since) {
  const folder = join(bundles, KINDS[kind].folder);
  if (!existsSync(folder)) return [];
  return readdirSync(folder)
    .filter((name) => name.endsWith(KINDS[kind].ends) && name.includes(`_${version}_`))
    .map((name) => ({ name, path: join(folder, name), at: statSync(join(folder, name)).mtimeMs }))
    .filter((file) => file.at >= since - 2000);
}

/**
 * What a made file is, asked of the file: each problem in words, and each fact the folder's table
 * shows. A problem stops the run before anything is laid out.
 */
export function asked(kind, bytes, { version, processor, program }) {
  const problems = [];
  const facts = [];
  if (kind === "nsis") {
    if (peProcessor(bytes) === null) problems.push("it is not a Windows program");
    const said = productVersion(bytes);
    if (said !== version) problems.push(`it says it installs version ${said ?? "nothing it names"}, and this tree is ${version}`);
    const inside = peProcessor(program);
    if (inside !== processor) problems.push(`the program it installs holds code for ${inside ?? "nothing this can read"}, and this build is for ${processor}`);
    const programSaid = productVersion(program);
    if (programSaid !== version) problems.push(`the program it installs says it is version ${programSaid ?? "nothing"}, and this tree is ${version}`);
    facts.push(`version ${said}`, `code for ${inside}`);
  } else if (kind === "appimage") {
    if (!isAppImage(bytes)) problems.push("it is not an AppImage");
    const held = elfProcessor(bytes);
    if (held !== processor) problems.push(`it runs on ${held ?? "nothing this can read"}, and this build is for ${processor}`);
    facts.push(`code for ${held}`);
  } else if (kind === "deb") {
    const read = debianPackage(bytes);
    if (!read) {
      problems.push("it is not a Debian package this can read");
    } else {
      const { Package: name, Version: said, Architecture: architecture } = read.fields;
      if (name !== PACKAGE) problems.push(`it installs the package ${name ?? "with no name"}, where ${PACKAGE} is expected`);
      if (said !== version) problems.push(`it says it is version ${said ?? "nothing"}, and this tree is ${version}`);
      if (architecture !== DEBIAN[processor]) problems.push(`it says it is for ${architecture ?? "nothing"}, and this build is for ${DEBIAN[processor]}`);
      if (!read.program) problems.push("it does not install usr/bin/lyonoyl");
      else if (elfProcessor(read.program) !== processor) problems.push(`the program it installs holds code for ${elfProcessor(read.program)}, and this build is for ${processor}`);
      facts.push(`version ${said}`, `for ${architecture}`);
    }
  }
  return { problems, facts };
}

/** Recomputes `SHA256SUMS` over every installer in the folder, and answers with what it holds. */
function summed(folder) {
  const digests = new Map();
  for (const name of readdirSync(folder)) {
    const path = join(folder, name);
    if (name === SUMS || name.startsWith(`${SUMS}.`) || !statSync(path).isFile()) continue;
    digests.set(name, sha256(path));
  }
  writeFileSync(join(folder, SUMS), sumsOf(digests));
  return digests;
}

/** The Rust target this machine's compiler builds for by default: the toolchain the tree pins, asked here. */
function hostTriple() {
  const asked = spawnSync("rustc", ["-vV"], { cwd: ROOT, encoding: "utf8", shell: process.platform === "win32" });
  return /^host:\s*(\S+)$/m.exec(asked.stdout ?? "")?.[1] ?? null;
}

/** The release on macOS: what `scripts/release/macos.sh` makes, laid out with its sum. */
async function onMacos({ version, processor, out, tests }) {
  if (tests) {
    console.log("On macOS the release runs the preflight, every test included, so the tests are not run a second time.");
  }
  const since = Date.now();
  const status = await new Promise((done) => {
    const child = spawn("bash", ["scripts/release/macos.sh", `--${processor}`], { cwd: ROOT, stdio: "inherit" });
    child.on("close", (code, signal) => done(signal ? 1 : (code ?? 1)));
  });
  if (status !== 0) return status;

  const image = join(ROOT, "target", "release", "bundle", "dmg", KINDS.dmg.named(version, processor));
  if (!existsSync(image) || statSync(image).mtimeMs < since - 2000) {
    console.log(red(`The release made no ${KINDS.dmg.named(version, processor)} where it writes one.`));
    return 1;
  }
  // The application the image was made from, asked for the version it says it is: the release has
  // asked the image itself everything else, from its signature to the processor it holds code for.
  const plist = join(ROOT, "target", "release", "bundle", "macos", "Lyonoyl Mail.app", "Contents", "Info.plist");
  const said = existsSync(plist) ? /<key>CFBundleShortVersionString<\/key>\s*<string>([^<]+)<\/string>/.exec(readFileSync(plist, "utf8"))?.[1] : null;
  if (said !== version) {
    console.log(red(`The application in the image says it is version ${said ?? "nothing"}, and this tree is ${version}.`));
    return 1;
  }
  mkdirSync(out, { recursive: true });
  copyFileSync(image, join(out, KINDS.dmg.named(version, processor)));
  const digests = summed(out);
  console.log(`\n${bold("Laid out")}\n`);
  console.log(`  ${KINDS.dmg.named(version, processor)}  ${megabytes(statSync(image).size)}  version ${said}, code for ${processor}`);
  console.log(`\n  ${relative(ROOT, out)}/, with ${SUMS} for ${covering(digests.size)} there\n`);
  return 0;
}

/** The release on Windows and Linux: built, asked and laid out here, step by step. */
async function elsewhere({ system, version, processor, out, tests }) {
  const STEP_MACHINE = "What this machine has for building Lyonoyl Mail";
  const STEP_TESTS = "The Rust tests";
  const STEP_BUILD = "Building the application and its installers";
  const STEP_ASKED = "What the build made";
  const STEP_LAID = "The installers laid out, with their sums";
  const titles = [STEP_MACHINE, ...(tests ? [STEP_TESTS] : []), STEP_BUILD, STEP_ASKED, STEP_LAID];

  const logs = join(out, "logs");
  mkdirSync(logs, { recursive: true });
  const logPath = join(logs, `${system.name}-${processor}.log`);
  const log = createWriteStream(logPath);
  const copy = (text) => log.write(text.replace(COLOUR, "").replaceAll("\r", ""));
  const terminal = process.stdout;
  const shown = { write: (text) => terminal.write(text), isTTY: terminal.isTTY, columns: terminal.columns };
  const steps = track(tests ? `installers-${system.name}-tests` : `installers-${system.name}`, "Step", titles, { root: ROOT, out: shown, copy });
  const say = (text) => {
    terminal.write(text);
    copy(text);
  };
  const results = [];
  const finished = (status) => {
    steps.end(status);
    say(`\n${bold("Summary")}\n`);
    for (const { step, ok, lines } of results) {
      say(`  ${ok ? green("✓") : red("✗")} ${step}  ${steps.timeOf(step) ?? ""}\n`);
      for (const line of lines) say(`      ${line}\n`);
    }
    say(`\n${status === 0 ? bold(`Done in ${span(steps.elapsed())}.`) : red(`Stopped after ${span(steps.elapsed())}.`)} The whole output: ${relative(ROOT, logPath)}\n`);
    log.end();
    return status;
  };
  const stop = (step, lines) => {
    steps.failed();
    results.push({ step, ok: false, lines });
    return finished(1);
  };
  // Another program, its output shown as it comes and kept in the log, and in `also` where given.
  const child = async (command, args, { env, also } = {}) => {
    const status = await run(command, args, {
      env,
      each: (text) => {
        steps.relay(text);
        also?.(text);
      },
    });
    steps.flush();
    return status;
  };

  say(`${bold(`Lyonoyl Mail ${version}, ${system.name === "windows" ? "Windows" : "Linux"} ${processor}`)}\n`);

  steps.step(STEP_MACHINE);
  if ((await child("node", ["scripts/checks/machine.mjs", "--build"])) !== 0) {
    return stop(STEP_MACHINE, ["This machine is not ready for a build: the list above says what stands in the way, and what to do."]);
  }
  results.push({ step: STEP_MACHINE, ok: true, lines: [] });

  if (tests) {
    steps.step(STEP_TESTS);
    if (await answers(1143)) {
      say("The development mail server answers on 1143, so the tests that ask a real server run against it.\n");
    } else {
      say("Nothing answers on 1143, so the tests that ask a real mail server skip themselves:\n  docker compose -f docker/mail-server/compose.yml up -d --wait starts it.\n");
    }
    const testsLog = join(logs, `${system.name}-${processor}-tests.log`);
    const testsOut = createWriteStream(testsLog);
    const status = await child("cargo", ["test", "--workspace", "--no-fail-fast"], { also: (text) => testsOut.write(text) });
    await new Promise((done) => testsOut.end(done));
    if (status !== 0) {
      const described = spawnSync("node", ["scripts/checks/failed-tests.mjs", "rust", testsLog], { cwd: ROOT, encoding: "utf8" });
      return stop(STEP_TESTS, (described.stdout ?? "").trim().split("\n"));
    }
    results.push({ step: STEP_TESTS, ok: true, lines: [] });
  }

  steps.step(STEP_BUILD);
  const environment = releaseEnvironment(process.env, { root: ROOT, home: homedir() });
  const since = Date.now();
  const bundles = system.kinds.join(",");
  if ((await child("npx", ["tauri", "build", "--bundles", bundles], { env: environment })) !== 0) {
    return stop(STEP_BUILD, ["The build failed: its last lines are above."]);
  }
  results.push({ step: STEP_BUILD, ok: true, lines: [] });

  steps.step(STEP_ASKED);
  const programPath = join(ROOT, "target", "release", system.program);
  if (!existsSync(programPath) || statSync(programPath).mtimeMs < since - 2000) {
    return stop(STEP_ASKED, [`The build left no new ${relative(ROOT, programPath)}.`]);
  }
  const program = readFileSync(programPath);
  const problems = [];
  const held = system.name === "windows" ? peProcessor(program) : elfProcessor(program);
  if (held !== processor) problems.push(`${system.program} holds code for ${held ?? "nothing this can read"}, and this build is for ${processor}`);
  const carried = timesCarried(program, homedir());
  if (carried > 0) {
    problems.push(
      `${system.program} carries the home directory it was built under, ${carried} times: cargo clean --release clears what an earlier build left, and then this builds it whole`,
    );
  }
  if (signsInToGoogle(environment)) {
    for (const half of COMPILED_IN) {
      if (!program.includes(Buffer.from(environment[half]))) problems.push(`${system.program} does not carry ${half}, so it signs nobody in to Google`);
    }
  }
  say(`${relative(ROOT, programPath)}: code for ${held}, ${megabytes(program.length)}\n`);

  const laid = [];
  for (const kind of system.kinds) {
    const found = made(join(ROOT, "target", "release", "bundle"), kind, version, since);
    if (found.length !== 1) {
      problems.push(found.length === 0 ? `the build made no ${KINDS[kind].ends} where it writes one` : `the build made ${found.length} files ending ${KINDS[kind].ends}, and one was expected`);
      continue;
    }
    const [file] = found;
    const answer = asked(kind, readFileSync(file.path), { version, processor, program });
    problems.push(...answer.problems.map((problem) => `${file.name}: ${problem}`));
    say(`${file.name}: ${answer.facts.join(", ")}\n`);
    laid.push({ from: file.path, named: KINDS[kind].named(version, processor), facts: answer.facts });
  }
  if (problems.length) return stop(STEP_ASKED, problems);
  results.push({
    step: STEP_ASKED,
    ok: true,
    lines: signsInToGoogle(environment) ? ["the Google client compiled in"] : ["no Google client: the identity file gave this build none, so it adds every account with a password"],
  });

  steps.step(STEP_LAID);
  for (const file of laid) copyFileSync(file.from, join(out, file.named));
  const digests = summed(out);
  const lines = laid.map((file) => `${file.named}  ${megabytes(statSync(join(out, file.named)).size)}  ${file.facts.join(", ")}`);
  lines.push(`${relative(ROOT, out)}${process.platform === "win32" ? "\\" : "/"}, with ${SUMS} for ${covering(digests.size)} there`);
  results.push({ step: STEP_LAID, ok: true, lines });
  return finished(0);
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  ROOT = resolve(fileURLToPath(new URL("../..", import.meta.url)));
  const words = process.argv.slice(2);
  const unknown = words.filter((word) => word !== "--tests");
  if (unknown.length) {
    console.error(red(`Not something this takes: ${unknown.join(" ")}. It takes --tests, and nothing else.`));
    process.exit(2);
  }
  const system = SYSTEMS[process.platform];
  if (!system) {
    console.error(red(`Lyonoyl Mail is built on macOS, Windows and Linux, and this is ${process.platform}.`));
    process.exit(1);
  }
  const version = versionIn(readFileSync(join(ROOT, "Cargo.toml"), "utf8"));
  if (!version) {
    console.error(red("Cargo.toml names no version under [workspace.package], so there is nothing to call this build."));
    process.exit(1);
  }
  const triple = hostTriple();
  const processor = processorOf(triple);
  if (!processor) {
    console.error(red(triple ? `Lyonoyl Mail is built for arm64 and x64, and this machine's Rust builds for ${triple}.` : "rustc did not answer, so which processor to build for is unknown. npm run check:machine says what is missing."));
    process.exit(1);
  }
  const out = join(ROOT, "target", "installers", version);
  const options = { system, version, processor, out, tests: words.includes("--tests") };
  process.exit(process.platform === "darwin" ? await onMacos(options) : await elsewhere(options));
}
