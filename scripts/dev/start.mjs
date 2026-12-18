// The way in for somebody who has just cloned this and does not know what it offers.
//
// `npm start` is the one command worth remembering, and it is the one npm itself suggests. It asks
// what you want in plain words and runs it. Everything it offers has its own name as well, for
// anybody who already knows which one they want — this is a door, not a layer.
//
// It offers only what this machine can actually do: the installers are made on every system, on
// macOS only with a certificate set up, and saying so is more use than offering a choice that fails
// three minutes later.

import { spawn } from "node:child_process";
import { createInterface } from "node:readline/promises";
import { existsSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

const mac = process.platform === "darwin";
const identity = process.env.LYONOYL_SIGNING_ENV ?? join(homedir(), ".config", "lyonoyl", "signing.env");
const canSign = mac && existsSync(identity);

// What this machine can actually do, which is not the same as what the project can do. The
// preflight is a bash script, and on Windows `npm` hands that to `cmd.exe`, which answers with a
// line about a file it does not know how to run. Offering it there is offering a door into a wall.
const canRunAShellScript = process.platform !== "win32";

const doors = [
  {
    say: "Work on the code",
    then: "Starts it with hot reload. Editing the interface updates the open window; editing Rust rebuilds and restarts it.",
    run: "app",
  },
  {
    say: "Build one to keep",
    then: "Produces an application you can move where you like and use. Takes a few minutes the first time.",
    run: "app:build",
  },
];

if (canRunAShellScript) {
  doors.push({
    say: "Check everything is sound",
    then: "Formatting, lints, the whole test suite, the architecture gates. What a release and a pull request pass.",
    run: "preflight",
  });
}

if (canSign) {
  doors.push({
    say: "Make the disk image",
    then: "The disk image another Mac opens: signed, notarized, stapled, asked what Gatekeeper makes of it, and laid out with its sum.",
    run: "app:release",
  });
  doors.push({
    say: "Make every installer",
    then: "macOS here, Windows in its guest and Linux in a container, each for arm64 and x64, gathered in one folder with their sums and a table. Needs the Windows guest and Docker.",
    run: "app:release:all",
  });
  doors.push({
    say: "Release it",
    then: "Every installer, made once, then laid out with the version's notes: the sums sealed and a manifest for each kind of copy. Needs notes.json and release.md in publish/<version>/, and the update key's password. For whoever publishes this.",
    run: "app:release:all:notes",
  });
} else if (!mac) {
  doors.push({
    say: "Make the installers",
    then: `${process.platform === "win32" ? "The -setup.exe installer" : "The .AppImage and the .deb"} for this system, each asked what it is and laid out with its sum.`,
    run: "app:release",
  });
}

const note =
  mac && !canSign ? `Releasing is not offered: no signing identity at ${identity}. docs/development/guide.md says how.` : null;

console.log("\nLyonoyl Mail\n");
doors.forEach((door, at) => {
  console.log(`  ${at + 1}  ${door.say}`);
  console.log(`     ${door.then}\n`);
});
if (note) console.log(`  ${note}\n`);

const asking = createInterface({ input: process.stdin, output: process.stdout });
const chosen = await asking.question(`  Which one? 1-${doors.length}, or Enter to stop: `);
asking.close();

const door = doors[Number(chosen) - 1];
if (!door) {
  console.log("\nNothing done.\n");
  process.exit(0);
}

console.log(`\n${door.say} — npm run ${door.run}\n`);

const running = spawn("npm", ["run", door.run], {
  stdio: "inherit",
  shell: process.platform === "win32",
});
running.on("exit", (code, signal) => process.exit(signal ? 0 : (code ?? 1)));
