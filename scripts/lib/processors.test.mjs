import { describe, expect, it } from "vitest";

import { processorAsked, processorOf, tripleFor } from "./processors.mjs";

describe("the processor a build is for", () => {
  it("names the processor of a Rust target as Apple, Microsoft and Node do, and no other", () => {
    expect(["aarch64-unknown-linux-gnu", "x86_64-pc-windows-msvc", "aarch64-apple-darwin"].map(processorOf)).toEqual(["arm64", "x64", "arm64"]);
    expect([processorOf("i686-pc-windows-msvc"), processorOf("riscv64gc-unknown-linux-gnu"), processorOf(""), processorOf(null)]).toEqual([null, null, null, null]);
  });

  it("finds the target for the other processor on the same system, and the same target for the same one", () => {
    expect(tripleFor("aarch64-pc-windows-msvc", "x64")).toBe("x86_64-pc-windows-msvc");
    expect(tripleFor("aarch64-apple-darwin", "x64")).toBe("x86_64-apple-darwin");
    expect(tripleFor("x86_64-apple-darwin", "arm64")).toBe("aarch64-apple-darwin");
    expect(tripleFor("aarch64-unknown-linux-gnu", "x64")).toBe("x86_64-unknown-linux-gnu");
    expect(tripleFor("aarch64-pc-windows-msvc", "arm64")).toBe("aarch64-pc-windows-msvc");
  });

  it("finds none where the system's target or the processor is not one a build is made for", () => {
    expect([tripleFor("i686-pc-windows-msvc", "x64"), tripleFor("aarch64-pc-windows-msvc", "x86"), tripleFor(null, "x64"), tripleFor("aarch64-apple-darwin", null)]).toEqual([
      null,
      null,
      null,
      null,
    ]);
  });

  it("reads the processor asked for after a command, the last where two are, and none where none is", () => {
    expect(processorAsked(["--build", "--x64"])).toBe("x64");
    expect(processorAsked(["--arm64"])).toBe("arm64");
    expect(processorAsked(["--arm64", "--x64"])).toBe("x64");
    expect([processorAsked([]), processorAsked(["--build", "--x86", "x64"])]).toEqual([null, null]);
  });
});
