// What a build of this application compiles in from outside the tree.
//
// The core reads these through `option_env!` while it is compiled, so they have to be in the
// environment of whatever compiles it: `npm run app`, `npm run app:build`. They live in the identity
// file the developer keeps outside the tree (AGENTS.md invariant 21), beside the signing identity.
//
// Only these names are read from it, and only to hand them to the compiler: the rest of that file is
// the signing identity, which has no business in a development build's environment. A value already
// in the environment wins, so a build can be made with another one without editing the file. Nothing
// here prints a value; what is said is whether one is there.
//
// A build without them is a build that signs in to no provider in the browser and adds accounts with
// a password alone, which is what a checkout anybody clones has to be able to make.
//
// A release compiles in one more, the update key's public half, and a build to try or to keep never
// does: a build with it looks for updates and installs one the key's other half sealed, and a build
// without it never looks.

import { existsSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";

/** The client this build signs people in to Google as, in the two halves Google issues it in. */
export const COMPILED_IN = ["LYONOYL_GOOGLE_CLIENT_ID", "LYONOYL_GOOGLE_CLIENT_SECRET"];

/** The update key's public half, which `scripts/release/make-update-key.sh` writes into the identity file. */
export const UPDATE_KEY = "LYONOYL_UPDATE_PUBKEY";

/** What a release compiles in: the client, and the update key's public half. */
export const RELEASED_IN = [...COMPILED_IN, UPDATE_KEY];

/** Where the identity file is, on every system: the same place under the home directory. */
export const IDENTITY_FILE =
  process.env.LYONOYL_SIGNING_ENV ?? join(homedir(), ".config", "lyonoyl", "signing.env");

/**
 * The environment to build in: `environment`, with what the identity file holds for the build under
 * `names`, which a release gives as `RELEASED_IN`.
 */
export function buildEnvironment(environment = process.env, file = IDENTITY_FILE, names = COMPILED_IN) {
  const held = existsSync(file) ? valuesIn(readFileSync(file, "utf8"), names) : {};
  const added = {};
  for (const name of names) {
    if (!environment[name] && held[name]) added[name] = held[name];
  }
  return { ...environment, ...added };
}

/** Whether a build in `environment` signs in to Google: both halves there, neither of them empty. */
export function signsInToGoogle(environment) {
  return COMPILED_IN.every((name) => Boolean(environment[name]));
}

/** Whether a build in `environment` updates itself: the update key's public half there, and not empty. */
export function updatesItself(environment) {
  return Boolean(environment[UPDATE_KEY]);
}

/**
 * The values the file sets for `names`, read the way a shell reads the file: `NAME='value'`, as the
 * file is written, or in double quotes, or bare, with `export` in front or not. A line that is a
 * comment sets nothing.
 */
export function valuesIn(text, names = COMPILED_IN) {
  const values = {};
  for (const line of text.split(/\r?\n/)) {
    const match = /^\s*(?:export\s+)?([A-Za-z_][A-Za-z0-9_]*)=(.*)$/.exec(line);
    if (!match || !names.includes(match[1])) continue;
    values[match[1]] = unquoted(match[2].trim());
  }
  return values;
}

/** A value without the quotes around it. */
function unquoted(value) {
  const quote = value[0];
  if (value.length >= 2 && (quote === "'" || quote === '"') && value.at(-1) === quote) {
    return value.slice(1, -1);
  }
  return value;
}
