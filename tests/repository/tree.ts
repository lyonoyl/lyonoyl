import { execFileSync } from "node:child_process";
import { lstatSync } from "node:fs";
import { join } from "node:path";

/** The repository's root, two folders above this one. */
export const root = join(__dirname, "..", "..");

/**
 * The files the next commit would hold, as paths from the root: what git tracks and what it would
 * add, less what is gone from the disk. A file moved and not yet staged is at its new path here and
 * not at its old one, so this is the tree as somebody working on it has it.
 */
export function tree(): string[] {
  const listed = execFileSync(
    "git",
    ["ls-files", "-z", "--cached", "--others", "--exclude-standard"],
    { cwd: root, encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
  );
  return [...new Set(listed.split("\0").filter(Boolean))]
    .filter((file) => {
      try {
        lstatSync(join(root, file));
        return true;
      } catch {
        return false;
      }
    })
    .sort();
}
