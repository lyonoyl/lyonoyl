import { readFileSync } from "node:fs";
import { basename, join } from "node:path";

import { describe, expect, it } from "vitest";

import { root, tree } from "./tree";

/**
 * Every image a container here starts from is named by its digest. A tag is a name its publisher can
 * move to another image whenever it likes, so a Dockerfile saying `ubuntu:24.04` builds from whatever
 * that name pointed at on the day; a digest is one image and no other, and a newer one comes in as a
 * change somebody makes. An image named in two files is named by one digest in both, so a move made
 * in one and forgotten in the other is caught here.
 */

/** A name and its digest: `ubuntu:24.04@sha256:` and the sixty-four hex digits Docker writes. */
const PINNED = /^[^\s@$]+@sha256:[0-9a-f]{64}$/;

/** The Dockerfiles in the tree: `Dockerfile`, and `<name>.Dockerfile` beside it. */
const dockerfiles = tree().filter((file) => /^(?:Dockerfile|.+\.Dockerfile)$/.test(basename(file)));

/**
 * What each `FROM` of a Dockerfile starts from, in order, less a stage an earlier `FROM` named and
 * `scratch`, neither of which pulls anything. Continued lines are joined first, the instruction and
 * `AS` are read in either case, as Docker reads them, and a flag such as `--platform` is passed over.
 * A `FROM` this cannot read is returned whole, so it is refused rather than missed.
 */
function imagesIn(text: string): string[] {
  const stages = new Set<string>();
  const images: string[] = [];
  for (const line of text.replace(/\\\r?\n/g, " ").split(/\r?\n/)) {
    if (!/^\s*FROM\s/i.test(line)) continue;
    const from = /^\s*FROM\s+(?:--\S+\s+)*(\S+)(?:\s+AS\s+(\S+))?\s*$/i.exec(line);
    if (!from) {
      images.push(line.trim());
      continue;
    }
    const [, image, stage] = from;
    if (image !== "scratch" && !stages.has(image.toLowerCase())) images.push(image);
    if (stage) stages.add(stage.toLowerCase());
  }
  return images;
}

const read = (file: string) => readFileSync(join(root, file), "utf8");

describe("every image a container starts from", () => {
  it("is named in each Dockerfile in the tree", () => {
    expect(dockerfiles.length).toBeGreaterThan(0);
    for (const file of dockerfiles) {
      expect(`${file}: ${imagesIn(read(file)).length > 0}`).toBe(`${file}: true`);
    }
  });

  it("is named by its digest", () => {
    const unpinned = dockerfiles.flatMap((file) =>
      imagesIn(read(file))
        .filter((image) => !PINNED.test(image))
        .map((image) => `${file}: ${image}`),
    );
    expect(unpinned).toEqual([]);
  });

  it("is named by one digest wherever it is named", () => {
    const digests = new Map<string, Set<string>>();
    for (const file of dockerfiles) {
      for (const image of imagesIn(read(file)).filter((named) => PINNED.test(named))) {
        const [name, digest] = image.split("@");
        digests.set(name, (digests.get(name) ?? new Set<string>()).add(digest));
      }
    }
    const split = [...digests].filter(([, found]) => found.size > 1).map(([name]) => name);
    expect(split).toEqual([]);
  });

  it("is read from a FROM as Docker reads it", () => {
    const digest = `sha256:${"0".repeat(64)}`;
    const text = [
      `FROM --platform=$BUILDPLATFORM golang:1.22@${digest} AS build`,
      "from build",
      "FROM scratch",
      "from \\",
      "  alpine:3.20",
      "FROM $BASE",
      "FROM alpine:3.20 AS one two",
    ].join("\n");
    expect(imagesIn(text)).toEqual([`golang:1.22@${digest}`, "alpine:3.20", "$BASE", "FROM alpine:3.20 AS one two"]);
  });
});
