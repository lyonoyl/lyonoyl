import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";

import {
  attachDroppedByToken,
  attachDroppedFile,
  droppedFiles,
  mentionsAttachment,
} from "./client";

vi.mock("@tauri-apps/api/core", async () => ({
  ...(await vi.importActual<typeof import("@tauri-apps/api/core")>(
    "@tauri-apps/api/core",
  )),
  invoke: vi.fn(),
}));
const invoking = vi.mocked(invoke);

describe("attachDroppedFile", () => {
  beforeEach(() => {
    invoking.mockReset();
    invoking.mockResolvedValue({ token: "t3", name: "a.pdf", bytes: "3" });
  });

  it("hands the core the bytes as they are, and says the rest in a header of ASCII alone", async () => {
    // As an argument the bytes would be a list of numbers in text, and a header refuses a letter
    // outside ASCII. The core reads this same header in `attaching.rs`, spelled the same way.
    const file = new File([new Uint8Array([1, 0, 255])], "Ζήτα 1&2=3+4%.pdf");

    await expect(attachDroppedFile(file, ["t1", "t2"])).resolves.toEqual({
      token: "t3",
      name: "a.pdf",
      bytes: "3",
    });

    expect(invoking).toHaveBeenCalledTimes(1);
    const [command, bytes, options] = invoking.mock.calls[0];
    expect(command).toBe("attach_dropped_file");
    expect([...new Uint8Array(bytes as ArrayBuffer)]).toEqual([1, 0, 255]);
    expect(options).toEqual({
      headers: {
        "Dropped-File":
          "name=%CE%96%CE%AE%CF%84%CE%B1+1%262%3D3%2B4%25.pdf&beside=t1&beside=t2",
      },
    });
  });

  it("reads nothing of a file no message could carry", async () => {
    // A film dropped by mistake is gigabytes, and read whole it would be held in this window.
    const file = new File(["film"], "film.mov");
    Object.defineProperty(file, "size", { value: 32 * 1024 * 1024 + 1 });
    const reading = vi.spyOn(file, "arrayBuffer");

    await expect(attachDroppedFile(file, [])).rejects.toMatchObject({
      code: "fileTooLarge",
    });
    expect(reading).not.toHaveBeenCalled();
    expect(invoking).not.toHaveBeenCalled();
  });

  it("says a file the system will not give could not be read", async () => {
    const file = new File(["gone"], "gone.txt");
    vi.spyOn(file, "arrayBuffer").mockRejectedValue(new Error("not found"));

    await expect(attachDroppedFile(file, [])).rejects.toMatchObject({
      code: "fileNotRead",
    });
    expect(invoking).not.toHaveBeenCalled();
  });
});

describe("files dropped where the core is handed them", () => {
  beforeEach(() => {
    invoking.mockReset();
  });

  it("are asked for by no more than a token, and no path goes either way", async () => {
    const told = [{ token: "d1", name: "one.txt", bytes: "3", folder: false }];
    const held = { token: "t3", name: "one.txt", bytes: "3" };
    invoking.mockResolvedValueOnce(told).mockResolvedValueOnce(held);

    await expect(droppedFiles()).resolves.toEqual(told);
    await expect(attachDroppedByToken("d1", ["t1", "t2"])).resolves.toEqual(held);

    expect(invoking.mock.calls).toEqual([
      ["dropped_files"],
      ["attach_dropped_by_token", { token: "d1", beside: ["t1", "t2"] }],
    ]);
  });
});

describe("mentionsAttachment", () => {
  it("asks with every letter and its accent as one character, as the core keeps its words", async () => {
    invoking.mockReset();
    invoking.mockResolvedValue(true);

    await expect(
      mentionsAttachment("Re\u0301sume\u0301", "en pie\u0300ce jointe"),
    ).resolves.toBe(true);

    expect(invoking.mock.calls).toEqual([
      [
        "mentions_attachment",
        { subject: "R\u00e9sum\u00e9", text: "en pi\u00e8ce jointe" },
      ],
    ]);
  });
});
