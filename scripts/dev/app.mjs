// `npm run app`, on all three systems.
//
// On macOS the Rust binary is handed to a runner that signs it before launching — see
// `scripts/dev/runner-macos.sh` for why, and `docs/development/guide.md` for what it buys. That runner is
// a shell script, which Windows cannot execute at all, and the signing it does would mean nothing
// on either of the other two: the keychain this is for is macOS's.
//
// So the choice is made here rather than in `package.json`, which has no way to make it.
//
// The core is compiled with what the identity file holds for a build — the client it signs people in
// to Google as — when the file holds it: see `scripts/lib/build-inputs.mjs`.

import { spawn } from "node:child_process";

import { buildEnvironment, signsInToGoogle } from "../lib/build-inputs.mjs";

const signing =
  process.platform === "darwin"
    ? // Resolved against `src-tauri`, which is where Tauri runs the runner from.
      ["--runner", "../scripts/dev/runner-macos.sh"]
    : [];

const environment = buildEnvironment();
// Said before the build rather than discovered in the window: without a client the first screen of
// adding an account is the form for a password, and nothing else says why.
if (!signsInToGoogle(environment)) {
  console.log("Signing in to Google is off in this build: the identity file gives no client.\n");
}

const tauri = spawn(
  "npx",
  ["tauri", "dev", ...signing, ...process.argv.slice(2)],
  { stdio: "inherit", shell: process.platform === "win32", env: environment },
);

tauri.on("exit", (code, signal) => {
  // A signal is how this ends when somebody presses Ctrl-C, and it is not a failure.
  process.exit(signal ? 0 : (code ?? 1));
});
