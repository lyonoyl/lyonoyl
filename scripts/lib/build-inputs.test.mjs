import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, describe, expect, it } from "vitest";

import { buildEnvironment, RELEASED_IN, signsInToGoogle, updatesItself, valuesIn } from "./build-inputs.mjs";

/** Made-up values, shaped like nothing anybody was issued. */
const ID = "client-id-for-a-test";
const SECRET = "client-secret-for-a-test";
const KEY = "update-key-for-a-test";

let folder = null;

/** An identity file holding `text`, in a folder of its own. */
function identityFile(text) {
  folder = mkdtempSync(join(tmpdir(), "build-inputs-"));
  const file = join(folder, "signing.env");
  writeFileSync(file, text);
  return file;
}

afterEach(() => {
  if (folder !== null) rmSync(folder, { recursive: true, force: true });
  folder = null;
});

describe("what a build compiles in", () => {
  it("takes the client from the identity file, as the file writes it", () => {
    const file = identityFile(
      [
        "APPLE_SIGNING_IDENTITY='the certificate'",
        `LYONOYL_GOOGLE_CLIENT_ID='${ID}'`,
        `LYONOYL_GOOGLE_CLIENT_SECRET='${SECRET}'`,
      ].join("\n"),
    );

    const built = buildEnvironment({ PATH: "/bin" }, file);

    expect(built.LYONOYL_GOOGLE_CLIENT_ID).toBe(ID);
    expect(built.LYONOYL_GOOGLE_CLIENT_SECRET).toBe(SECRET);
    expect(built.PATH).toBe("/bin");
    expect(signsInToGoogle(built)).toBe(true);
  });

  it("hands the compiler nothing else the file holds", () => {
    const file = identityFile(
      [
        "APPLE_SIGNING_IDENTITY='the certificate'",
        "APPLE_API_KEY_PATH='/somewhere/key.p8'",
        "LYONOYL_UPDATE_KEY_PATH='/somewhere/update.key'",
        `LYONOYL_GOOGLE_CLIENT_ID='${ID}'`,
      ].join("\n"),
    );

    const built = buildEnvironment({}, file);

    expect(Object.keys(built)).toEqual(["LYONOYL_GOOGLE_CLIENT_ID"]);
  });

  it("lets a value already in the environment stand over the file's", () => {
    const file = identityFile(`LYONOYL_GOOGLE_CLIENT_ID='${ID}'`);

    const built = buildEnvironment({ LYONOYL_GOOGLE_CLIENT_ID: "another" }, file);

    expect(built.LYONOYL_GOOGLE_CLIENT_ID).toBe("another");
  });

  it("builds without a client where there is no identity file", () => {
    const built = buildEnvironment({ PATH: "/bin" }, join(tmpdir(), "nothing-here", "signing.env"));

    expect(built).toEqual({ PATH: "/bin" });
    expect(signsInToGoogle(built)).toBe(false);
  });

  it("builds without a client where only one half is there", () => {
    const file = identityFile(`LYONOYL_GOOGLE_CLIENT_ID='${ID}'`);

    expect(signsInToGoogle(buildEnvironment({}, file))).toBe(false);
  });

  it("takes an empty value as none", () => {
    const file = identityFile("LYONOYL_GOOGLE_CLIENT_ID=''\nLYONOYL_GOOGLE_CLIENT_SECRET=");

    const built = buildEnvironment({}, file);

    expect(built).toEqual({});
    expect(signsInToGoogle(built)).toBe(false);
  });

  it("reads double quotes, bare values, export and the line ends of every system", () => {
    expect(
      valuesIn(
        [
          `export LYONOYL_GOOGLE_CLIENT_ID="${ID}"`,
          `LYONOYL_GOOGLE_CLIENT_SECRET=${SECRET}`,
        ].join("\r\n"),
      ),
    ).toEqual({ LYONOYL_GOOGLE_CLIENT_ID: ID, LYONOYL_GOOGLE_CLIENT_SECRET: SECRET });
  });

  it("keeps an equals sign inside a value", () => {
    expect(valuesIn("LYONOYL_GOOGLE_CLIENT_SECRET='a=b=c'")).toEqual({
      LYONOYL_GOOGLE_CLIENT_SECRET: "a=b=c",
    });
  });

  it("reads nothing from a line that is a comment", () => {
    expect(valuesIn(`# LYONOYL_GOOGLE_CLIENT_ID='${ID}'`)).toEqual({});
  });
});

describe("what a release compiles in besides", () => {
  const everything = () =>
    identityFile(
      [
        `LYONOYL_GOOGLE_CLIENT_ID='${ID}'`,
        `LYONOYL_GOOGLE_CLIENT_SECRET='${SECRET}'`,
        "LYONOYL_UPDATE_KEY_PATH='/somewhere/update.key'",
        `LYONOYL_UPDATE_PUBKEY='${KEY}'`,
      ].join("\n"),
    );

  it("takes the update key's public half, and not where its secret half is", () => {
    const built = buildEnvironment({}, everything(), RELEASED_IN);

    expect(built).toEqual({ LYONOYL_GOOGLE_CLIENT_ID: ID, LYONOYL_GOOGLE_CLIENT_SECRET: SECRET, LYONOYL_UPDATE_PUBKEY: KEY });
    expect(updatesItself(built)).toBe(true);
  });

  it("is never what a build to try or to keep is given, so that build never looks for updates", () => {
    const built = buildEnvironment({}, everything());

    expect(Object.keys(built).sort()).toEqual(["LYONOYL_GOOGLE_CLIENT_ID", "LYONOYL_GOOGLE_CLIENT_SECRET"]);
    expect(updatesItself(built)).toBe(false);
  });

  it("takes no key where the file names none or names it empty", () => {
    const none = buildEnvironment({}, identityFile(`LYONOYL_GOOGLE_CLIENT_ID='${ID}'`), RELEASED_IN);
    expect(updatesItself(none)).toBe(false);

    const empty = buildEnvironment({}, identityFile("LYONOYL_UPDATE_PUBKEY=''"), RELEASED_IN);
    expect(empty).toEqual({});
    expect(updatesItself(empty)).toBe(false);
  });

  it("reads the key from the lines a build is handed on its standard input", () => {
    expect(valuesIn(`LYONOYL_GOOGLE_CLIENT_ID=${ID}\nLYONOYL_UPDATE_PUBKEY=${KEY}\n`, RELEASED_IN)).toEqual({
      LYONOYL_GOOGLE_CLIENT_ID: ID,
      LYONOYL_UPDATE_PUBKEY: KEY,
    });
    expect(valuesIn(`LYONOYL_UPDATE_PUBKEY=${KEY}`)).toEqual({});
  });
});
