import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { I18nProvider } from "@/shared/i18n";
import { RenameFolder } from "./RenameFolder";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return { ...actual, renameFolder: vi.fn() };
});

const client = await import("@/shared/ipc/client");
const renaming = vi.mocked(client.renameFolder);

beforeEach(() => {
  renaming.mockReset();
});

/** A button that opens the panel, as a row's menu does, so the focus has a way back. */
function Host({ name, onChanged }: { name: string; onChanged: () => void }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>
        Opener
      </button>
      {open && (
        <RenameFolder
          accountId="acc-1"
          email="zeta@example.com"
          signsIn="password"
          folderId="7"
          name={name}
          onChanged={onChanged}
          onReconnect={() => setOpen(false)}
          onClose={() => setOpen(false)}
        />
      )}
    </>
  );
}

function openRenaming(name: string) {
  const onChanged = vi.fn();
  render(
    <I18nProvider initial="en">
      <Host name={name} onChanged={onChanged} />
    </I18nProvider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Opener" }));
  return onChanged;
}

function field() {
  return screen.getByRole("textbox", { name: "Folder name" }) as HTMLInputElement;
}

function rename() {
  return screen.getByRole("button", { name: "Rename" }) as HTMLButtonElement;
}

function type(name: string) {
  fireEvent.change(field(), { target: { value: name } });
}

describe("renaming a folder", () => {
  it("starts from the name it has, and gives it the one typed", async () => {
    renaming.mockResolvedValue(undefined);
    const onChanged = openRenaming("Projects 2026");

    expect(screen.getByRole("dialog", { name: "Rename folder" })).toBeTruthy();
    expect(field().value).toBe("Projects 2026");
    type("Projects 2027");
    fireEvent.click(rename());

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(renaming).toHaveBeenCalledWith("acc-1", "7", "Projects 2027");
    expect(onChanged).toHaveBeenCalledTimes(1);
  });

  it("closes without asking the server when the name is left as it was", () => {
    const onChanged = openRenaming("Projects 2026");

    // Spaces around a name are not part of it: the core takes them off.
    type(" Projects 2026 ");
    fireEvent.click(rename());

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(renaming).not.toHaveBeenCalled();
    expect(onChanged).not.toHaveBeenCalled();
  });

  it("asks nothing while the name is blank", () => {
    openRenaming("Projects 2026");

    type("  ");
    fireEvent.submit(field().closest("form")!);

    expect(rename().disabled).toBe(true);
    expect(renaming).not.toHaveBeenCalled();
  });

  it("says the server refused in the window's words, never the server's, and reads the folders again", async () => {
    renaming.mockRejectedValue({
      code: "folderChangeRefused",
      message: "NO [CANNOT] Mailbox is held by the delivery agent",
      path: null,
    });
    const onChanged = openRenaming("Projects 2026");
    type("Projects 2027");
    fireEvent.click(rename());

    expect((await screen.findByRole("alert")).textContent).toBe(
      "The mail server refused this change",
    );
    expect(screen.queryByText(/delivery agent/)).toBeNull();
    expect(field().value).toBe("Projects 2027");
    // A refusal without a reason may be a folder renamed or a name taken on another device.
    expect(onChanged).toHaveBeenCalledTimes(1);
  });

  it("says the folder is no longer on the server as it was read, and reads the folders again", async () => {
    // Deleted, renamed or made again under its name on another device since the last read.
    renaming.mockRejectedValue({ code: "folderNotThere", message: "", path: null });
    const onChanged = openRenaming("Projects 2026");
    type("Projects 2027");
    fireEvent.click(rename());

    expect((await screen.findByRole("alert")).textContent).toBe(
      "This folder has already been deleted, renamed or replaced on the mail server, so Lyonoyl\u00a0Mail changed nothing. The sidebar will show what is on the server in a moment",
    );
    expect(onChanged).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("dialog")).toBeTruthy();
  });

  it("says a name kept from elsewhere is longer than a folder here may have", async () => {
    renaming.mockRejectedValue({ code: "folderNameTooLong", message: "", path: null });
    const onChanged = openRenaming("Projects 2026");
    type("Projects 2027");
    fireEvent.click(rename());

    expect((await screen.findByRole("alert")).textContent).toBe(
      "Lyonoyl\u00a0Mail cannot give a folder a name this long. Make it shorter",
    );
    expect(onChanged).not.toHaveBeenCalled();
  });

  it("says the server is being asked, and stays until it answers", () => {
    renaming.mockReturnValue(new Promise(() => {}));
    openRenaming("Projects 2026");
    type("Projects 2027");

    fireEvent.click(rename());
    fireEvent.click(rename());

    expect(screen.getByRole("status").textContent).toBe("Renaming the folder…");
    const cancel = screen.getByRole("button", { name: "Cancel" }) as HTMLButtonElement;
    expect(cancel.disabled).toBe(true);
    expect(rename().getAttribute("aria-disabled")).toBe("true");
    expect(rename().disabled).toBe(false);
    expect(renaming).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(field(), { key: "Escape" });
    expect(screen.getByRole("dialog")).toBeTruthy();
  });

  it("says a name another folder of the account has is taken", async () => {
    renaming.mockRejectedValue({ code: "folderNameTaken", message: "", path: null });
    openRenaming("Projects 2026");
    type("Archive");
    fireEvent.click(rename());

    expect((await screen.findByRole("alert")).textContent).toBe(
      "This account already has a folder with that name",
    );
  });
});
