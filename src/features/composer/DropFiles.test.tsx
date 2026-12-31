import { createEvent, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { DropFiles } from "./DropFiles";
import type { Dropped } from "./dropped";

vi.mock("@/shared/ipc/client", () => ({
  attachDroppedByToken: vi.fn(),
  attachDroppedFile: vi.fn(),
  droppedFiles: vi.fn(),
}));
const { attachDroppedByToken, attachDroppedFile, droppedFiles } = await import(
  "@/shared/ipc/client"
);
const byToken = vi.mocked(attachDroppedByToken);
const itsBytes = vi.mocked(attachDroppedFile);
const askingTheCore = vi.mocked(droppedFiles);

const HINT = "Drop them here";
const MAC = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15";
const WINDOWS = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36";
const LINUX = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15";
/** What WebKitGTK says of files, and of a link, which brings its text along. */
const LINUX_FILES = ["text/uri-list", "text/html"];
const LINUX_LINK = ["text/plain", "text/html", "text/uri-list"];

function runningOn(agent: string) {
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue(agent);
}

/** What the system hands the page for files dragged in from outside the window. */
function filesHeld(...things: { file: File; folder?: boolean }[]) {
  return {
    types: ["Files"],
    dropEffect: "",
    items: things.map(({ file, folder = false }) => ({
      getAsFile: (): File | null => file,
      webkitGetAsEntry: () => ({ isDirectory: folder }),
    })),
  };
}

/** Fires one event of a drag, and answers whether the engine was left to do something of its own. */
function drag(
  kind: "dragEnter" | "dragOver" | "dragLeave" | "drop",
  onto: Element,
  transfer: object,
): boolean {
  const event = createEvent[kind](onto);
  Object.defineProperty(event, "dataTransfer", { value: transfer });
  return fireEvent(onto, event);
}

function renderDropFiles(takes = true) {
  const onFiles = vi.fn<(dropped: Promise<Dropped[]>) => void>();
  render(
    <DropFiles takes={takes} hint={HINT} onFiles={onFiles}>
      <input aria-label="Subject" />
      <textarea aria-label="Message" />
    </DropFiles>,
  );
  return {
    onFiles,
    subject: screen.getByLabelText("Subject"),
    text: screen.getByLabelText("Message"),
  };
}

/** What was handed over at the one drop there was, without the way each is attached. */
async function handedOver(onFiles: ReturnType<typeof renderDropFiles>["onFiles"]) {
  expect(onFiles).toHaveBeenCalledTimes(1);
  return (await onFiles.mock.calls[0][0]).map(({ name, size, folder }) => ({
    name,
    size,
    folder,
  }));
}

describe("DropFiles", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    runningOn(MAC);
  });
  afterEach(() => vi.restoreAllMocks());

  it("says files can be dropped for as long as they are held over it", () => {
    const { subject, text } = renderDropFiles();
    const held = filesHeld({ file: new File(["one"], "one.txt") });
    expect(screen.queryByText(HINT)).toBeNull();

    // An answer to the first event as well as to the ones after it: the engine that hears none
    // there takes the drop as refused until the next.
    expect(drag("dragEnter", text, held), "the drop was not made possible").toBe(false);
    expect(held.dropEffect).toBe("copy");
    const hint = screen.getByText(HINT);

    // The hint comes up under the pointer, and the files go onto it from the text, and from it
    // onto the subject: over the message all along. Taken down in between, it would blink.
    drag("dragEnter", hint, held);
    drag("dragLeave", text, held);
    expect(screen.getByText(HINT)).toBe(hint);
    drag("dragEnter", subject, held);
    drag("dragLeave", hint, held);
    held.dropEffect = "";
    expect(drag("dragOver", subject, held)).toBe(false);
    expect(held.dropEffect).toBe("copy");
    expect(screen.getByText(HINT)).toBe(hint);

    // Out of the window, or let go of with Escape: off the last thing they were on, onto nothing.
    drag("dragLeave", subject, held);
    expect(screen.queryByText(HINT)).toBeNull();

    drag("dragEnter", text, held);
    drag("drop", text, held);
    expect(screen.queryByText(HINT), "the hint outlived the drop").toBeNull();
  });

  it("hands over every file dropped, and tells a folder from a file", async () => {
    const { onFiles, text } = renderDropFiles();
    const one = new File(["one"], "one.txt");
    const two = new File(["two"], "two.txt");
    const folder = new File([], "Photos");
    const held = filesHeld({ file: one }, { file: folder, folder: true }, { file: two });

    expect(drag("drop", text, held), "the engine was left to act on the files").toBe(false);
    // The engine lets go of what was dropped once the drop is answered.
    held.items.length = 0;

    expect(await handedOver(onFiles)).toEqual([
      { name: "one.txt", size: 3, folder: false },
      { name: "Photos", size: 0, folder: true },
      { name: "two.txt", size: 3, folder: false },
    ]);
    // Each is attached as the file it is, beside whatever the message holds by then.
    const dropped = await onFiles.mock.calls[0][0];
    void dropped[2].attach(["t1"]);
    expect(itsBytes.mock.calls).toEqual([[two, ["t1"]]]);
    expect(askingTheCore, "the core was asked for what the page has").not.toHaveBeenCalled();
  });

  it("takes a document that is a folder underneath as the archive the engine made of it", async () => {
    // WebKit says of it both that it is a directory and that it is a file of this kind.
    const { onFiles, text } = renderDropFiles();
    const letter = new File(["PK"], "Letter.rtfd.zip", { type: "application/zip" });

    drag("drop", text, filesHeld({ file: letter, folder: true }));

    expect(await handedOver(onFiles)).toEqual([
      { name: "Letter.rtfd.zip", size: 2, folder: false },
    ]);
  });

  it("passes over what is dropped beside the files and is no file", async () => {
    const { onFiles, text } = renderDropFiles();
    const one = new File(["one"], "one.txt");
    const held = filesHeld({ file: one });
    held.items.unshift({
      getAsFile: () => null,
      webkitGetAsEntry: () => ({ isDirectory: false }),
    });

    drag("drop", text, held);

    expect(await handedOver(onFiles)).toEqual([
      { name: "one.txt", size: 3, folder: false },
    ]);
  });

  describe("on Linux, where the engine keeps files from the page", () => {
    beforeEach(() => runningOn(LINUX));

    it("knows files by what is said of them, and asks the core which they were", async () => {
      askingTheCore.mockResolvedValue([
        { token: "d1", name: "one.txt", bytes: "3", folder: false },
        { token: "d2", name: "Photos", bytes: "4096", folder: true },
      ]);
      const { onFiles, text } = renderDropFiles();
      const held = { types: LINUX_FILES, dropEffect: "", items: [], files: [] };

      expect(drag("dragEnter", text, held), "the drop was not made possible").toBe(false);
      expect(held.dropEffect).toBe("copy");
      expect(screen.getByText(HINT)).toBeTruthy();
      expect(askingTheCore, "asked before anything was dropped").not.toHaveBeenCalled();
      // Left to the engine, the whole path of each is written into the field it was dropped on.
      expect(drag("drop", text, held), "the engine was left to act on the files").toBe(false);

      expect(await handedOver(onFiles)).toEqual([
        { name: "one.txt", size: 3, folder: false },
        { name: "Photos", size: 4096, folder: true },
      ]);
      const dropped = await onFiles.mock.calls[0][0];
      void dropped[0].attach(["t1"]);
      expect(byToken.mock.calls).toEqual([["d1", ["t1"]]]);
    });

    it("asks the core as well where an engine does say files are dragged", async () => {
      // Another version of the engine hands them over. One way for the system, whatever version it
      // has, so what is tried on one of them holds on the other.
      askingTheCore.mockResolvedValue([]);
      const { onFiles, text } = renderDropFiles();

      drag("drop", text, filesHeld({ file: new File(["one"], "one.txt") }));

      expect(await handedOver(onFiles)).toEqual([]);
      expect(askingTheCore).toHaveBeenCalledTimes(1);
    });

    it("lets a link go by, and asks nobody about files refused while none may be taken", () => {
      const { onFiles, text } = renderDropFiles(false);

      const link = { types: LINUX_LINK, dropEffect: "", items: [] };
      expect(drag("dragOver", text, link)).toBe(true);
      expect(drag("drop", text, link), "a link was taken for a file").toBe(true);
      const held = { types: LINUX_FILES, dropEffect: "", items: [] };
      expect(drag("dragOver", text, held)).toBe(false);
      expect(held.dropEffect).toBe("none");
      expect(drag("drop", text, held), "a path was left to the text field").toBe(false);

      expect(onFiles).not.toHaveBeenCalled();
      expect(askingTheCore).not.toHaveBeenCalled();
    });
  });

  it("refuses files while none may be taken, and leaves them to nobody else", () => {
    // Left to the engine, a file dropped on a message going out would write its path into it.
    const { onFiles, text } = renderDropFiles(false);
    const held = filesHeld({ file: new File(["one"], "one.txt") });

    for (const kind of ["dragEnter", "dragOver"] as const) {
      held.dropEffect = "";
      expect(drag(kind, text, held), kind).toBe(false);
      expect(held.dropEffect, kind).toBe("none");
      expect(screen.queryByText(HINT)).toBeNull();
    }

    expect(drag("drop", text, held)).toBe(false);
    expect(onFiles).not.toHaveBeenCalled();
  });

  it("lets text and what the window drags inside itself go by", () => {
    const { onFiles, text } = renderDropFiles();

    // The address of a page alone is a link still, where the engine says of files that they are.
    for (const [agent, type] of [
      [MAC, "text/plain"],
      [MAC, "application/x-lyonoyl-account"],
      [LINUX, "application/x-lyonoyl-account"],
      [MAC, "text/uri-list"],
      [WINDOWS, "text/uri-list"],
    ]) {
      runningOn(agent);
      const held = { types: [type], dropEffect: "", items: [] };
      expect(drag("dragEnter", text, held), type).toBe(true);
      expect(drag("dragOver", text, held), type).toBe(true);
      expect(held.dropEffect).toBe("");
      expect(screen.queryByText(HINT)).toBeNull();
      expect(drag("drop", text, held), type).toBe(true);
    }
    expect(onFiles).not.toHaveBeenCalled();
  });
});
