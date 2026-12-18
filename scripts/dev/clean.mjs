// `npm run app:clean`: builds the application as it is at its first start, opens it, and once it is
// quit, takes away everything it left.
//
// It is this application in every part, real mail and signing in to Google included when the identity
// file gives the client, over a profile of its own that it empties at every start, with its secrets
// filed in the keychain under a name of its own. It never opens the real profile or reads the real
// application's secrets, and it is a different application to the system, so it runs beside the real
// one. It exists to show the first start as a person meets it, adding an account from the beginning,
// as often as that is wanted.
//
// macOS only: what it takes away afterwards is the keychain's, and the folders macOS keeps for an
// application.

import { spawn, spawnSync } from "node:child_process";
import {
  chmodSync,
  existsSync,
  lstatSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
} from "node:fs";
import { homedir } from "node:os";
import { dirname, isAbsolute, join, resolve } from "node:path";
import { setTimeout as after } from "node:timers/promises";
import { fileURLToPath, pathToFileURL } from "node:url";

import { buildEnvironment, signsInToGoogle } from "../lib/build-inputs.mjs";

/** What the system knows this build as: the real application's identifier, with a word after it. */
export const IDENTIFIER = "com.lyonoyl.mail.clean";

/**
 * The folder its profile is kept in, and the name its keychain entries are filed under: one name for
 * both, as the core gives them under its `clean` feature, in `src-tauri/src/bootstrap/mod.rs` and
 * `src-tauri/src/infrastructure/secure_storage/mod.rs`. Longer than the real application's
 * `Lyonoyl Mail`, so no match on it, whole or in part, can be one of the real entries.
 */
export const NAME = "Lyonoyl Mail Clean";

/**
 * Every place a run of this build leaves something, each named for this build alone: under `home`, its
 * profile, the copies of the files it opened, and what macOS and its web view keep for an application
 * by its identifier; and what macOS keeps by the same identifier in the folders it gives the person
 * for caches and for temporary files, `cache` and `temp`. A folder not given adds nothing.
 */
export function leftovers(home, { cache, temp } = {}) {
  const library = join(home, "Library");
  const theSystems = [cache, temp].filter((folder) => typeof folder === "string" && isAbsolute(folder));
  return [
    join(library, "Application Support", NAME),
    join(library, "Caches", NAME),
    join(library, "Caches", IDENTIFIER),
    join(library, "WebKit", IDENTIFIER),
    join(library, "HTTPStorages", IDENTIFIER),
    join(library, "HTTPStorages", `${IDENTIFIER}.binarycookies`),
    join(library, "Saved Application State", `${IDENTIFIER}.savedState`),
    ...theSystems.map((folder) => join(folder, IDENTIFIER)),
  ];
}

/**
 * Every place a run of this build left something, as `leftovers` names them, taken away with
 * everything in it.
 */
export function takeAwayTheLeftovers(home, theSystems) {
  for (const path of leftovers(home, theSystems)) takeAway(path);
}

/**
 * One place, taken away whole. The core leaves the folder of every file the application opened
 * read-only, and the copy in it too, so that nothing writes into a copy about to go; a read-only
 * folder cannot lose what it holds, so every folder is made its owner's to change first, as the
 * core's own sweep does. A link is taken away as a link, and nothing here follows one.
 */
function takeAway(path) {
  openedUp(path);
  rmSync(path, { recursive: true, force: true });
}

/** A folder, and every folder in it, made its owner's to read, enter, and change. */
function openedUp(path) {
  const entry = lstatSync(path, { throwIfNoEntry: false });
  if (!entry?.isDirectory()) return;
  if ((entry.mode & 0o700) !== 0o700) chmodSync(path, (entry.mode & 0o7777) | 0o700);
  for (const name of readdirSync(path)) openedUp(join(path, name));
}

/** A folder macOS gives the person, as `getconf` names it, or nothing when it names none. */
const theFolder = (name) => spawnSync("getconf", [name], { encoding: "utf8" }).stdout?.trim();

const LSREGISTER =
  "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";

const bold = (what) => `\u001b[1m${what}\u001b[0m`;
const red = (what) => console.error(`\u001b[31m${what}\u001b[0m`);
const no = (what) => {
  red(what);
  process.exit(1);
};

const running = (app) => spawnSync("pgrep", ["-f", `${app}/Contents/MacOS/`]).status === 0;

/**
 * Ends a copy that is running and waits for it. Ended rather than asked to quit: everything it holds
 * is about to be taken away, so there is nothing for it to save on the way out.
 */
async function stop(app) {
  spawnSync("pkill", ["-f", `${app}/Contents/MacOS/`]);
  for (let waited = 0; running(app) && waited < 50; waited++) await after(200);
  return !running(app);
}

/**
 * Takes every keychain entry filed under this build's name out of the keychain. The keychain removes
 * the first entry it finds by that name each time it is asked, and answers 44 once there is none
 * left. Entries an earlier build made are among them, and they have to go before a new build starts:
 * the keychain would ask the person before letting a new build read them.
 */
function forgetTheSecrets() {
  for (let taken = 0; taken < 100; taken++) {
    const asked = spawnSync("security", ["delete-generic-password", "-s", NAME], {
      stdio: "ignore",
      timeout: 30_000,
    });
    if (asked.status === 44) return;
    if (asked.status !== 0) no(`The keychain would not give up an entry filed under ${NAME}.`);
  }
  no(`More entries are filed under ${NAME} than a run of this build makes: nothing more was taken.`);
}

/** What a run of this build kept, taken away: its profile, its keychain entries, and its traces. */
function takeAwayWhatItKept() {
  const theSystems = { cache: theFolder("DARWIN_USER_CACHE_DIR"), temp: theFolder("DARWIN_USER_TEMP_DIR") };
  takeAwayTheLeftovers(homedir(), theSystems);
  spawnSync("defaults", ["delete", IDENTIFIER], { stdio: "ignore" });
  forgetTheSecrets();
}

/** The application itself, taken away, and out of the system's list of applications first. */
function takeAwayTheApplication(app) {
  if (!existsSync(app)) return;
  spawnSync(LSREGISTER, ["-u", app], { stdio: "ignore" });
  rmSync(app, { recursive: true, force: true });
}

async function run() {
  // Every path below is the repository's, wherever this was started from.
  process.chdir(join(dirname(fileURLToPath(import.meta.url)), "..", ".."));

  if (process.platform !== "darwin") {
    no("The application at its first start is macOS only: what it takes away afterwards is macOS's.");
  }
  if (process.argv.length > 2) {
    no(`It takes nothing after it: npm run app:clean. Not: ${process.argv.slice(2).join(" ")}`);
  }

  // The client it signs people in to Google as, from the identity file, and nothing that would sign
  // it, notarize it, or have it look for updates: it is an application to look at, not one to keep or
  // to send anybody.
  const environment = buildEnvironment();
  for (const name of Object.keys(environment)) {
    if (name.startsWith("APPLE_") || name.startsWith("LYONOYL_UPDATE_")) delete environment[name];
  }
  if (!signsInToGoogle(environment)) {
    console.log("Signing in to Google is off in this build: the identity file gives no client.\n");
  }

  const built = "target/release/bundle/macos/Lyonoyl Mail.app";
  const home = resolve("target", "clean");
  const app = join(home, "Lyonoyl Mail.app");
  const kept = join(home, "kept", "Lyonoyl Mail.app");
  const log = join(home, "last-run.log");

  // What the bundler writes over is the application `npm run app:build` left there, and nobody asked
  // for that to go. It is set aside for the build and put back after it, whatever the build does.
  mkdirSync(home, { recursive: true });
  const setAside = existsSync(built);
  if (setAside) {
    rmSync(kept, { recursive: true, force: true });
    mkdirSync(join(home, "kept"), { recursive: true });
    renameSync(built, kept);
  }
  const putBack = () => {
    if (setAside && existsSync(kept)) {
      rmSync(built, { recursive: true, force: true });
      renameSync(kept, built);
      rmSync(join(home, "kept"), { recursive: true, force: true });
    }
  };

  console.log(`\n${bold("Building the application at its first start")}\n`);

  // Ctrl-C reaches the build as well, which stops; the application set aside is put back below
  // rather than left where this script moved it.
  const throughTheBuild = () => {};
  process.on("SIGINT", throughTheBuild);
  // Its own identity, so the system sees another application: the rule that one copy runs at a time
  // and the window's own storage both go by it.
  const config = JSON.stringify({ identifier: IDENTIFIER });
  const building = await new Promise((done) => {
    const it = spawn(
      "npx",
      ["tauri", "build", "--bundles", "app", "--features", "clean", "--config", config],
      { stdio: "inherit", env: environment },
    );
    it.on("exit", (code) => done(code ?? 1));
  });
  process.off("SIGINT", throughTheBuild);

  if (building !== 0) {
    putBack();
    no("The build failed: what it said is above.");
  }

  // A copy an earlier run left open is the old build, and what it holds is about to be taken away.
  if (running(app) && !(await stop(app))) {
    putBack();
    no(`The copy already running did not stop. Quit it, and run this again: ${app}`);
  }

  takeAwayTheApplication(app);
  renameSync(built, app);
  putBack();
  // From nothing: whatever an earlier run left, its keychain entries included.
  takeAwayWhatItKept();

  // Opened the way Finder opens it, with what it says written down, so a start that fails is said
  // here rather than left as a window that never came.
  spawnSync("open", ["--stdout", log, "--stderr", log, app]);
  await after(5000);

  if (!running(app)) {
    const said = existsSync(log) ? readFileSync(log, "utf8").trim().split("\n").slice(-20).join("\n") : "";
    red(`It stopped as it started. What it said:\n${said || "nothing"}`);
    takeAwayWhatItKept();
    takeAwayTheApplication(app);
    process.exit(1);
  }

  console.log(`\n${bold("Running")}\n`);
  console.log(`  ${app}\n`);
  console.log("  The application as at its first start, beside the real one, whose profile and keychain");
  console.log("  entries it never opens. Quit it when you are done, and everything it left goes then.");
  console.log("  Ctrl-C here ends it the same way.\n");

  // Ctrl-C ends the application, and what it left is taken away below. A second one leaves both as
  // they are, for the next run to take away.
  let ending = false;
  process.on("SIGINT", () => {
    if (ending) {
      console.log("\nLeft as it is: the next npm run app:clean takes away what it left.");
      process.exit(130);
    }
    ending = true;
    spawnSync("pkill", ["-f", `${app}/Contents/MacOS/`]);
  });
  while (running(app)) await after(500);

  takeAwayWhatItKept();
  takeAwayTheApplication(app);
  console.log(`${bold("Quit")}: its profile, its keychain entries, and the application itself are gone.`);
  console.log("The real application's were never opened.\n");
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  await run();
}
