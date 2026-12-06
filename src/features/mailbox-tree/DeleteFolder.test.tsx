import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { LONGEST_FOLDER_NAME } from "@/entities/folder";
import { I18nProvider } from "@/shared/i18n";
import { DeleteFolder } from "./DeleteFolder";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return { ...actual, deleteFolder: vi.fn() };
});

const client = await import("@/shared/ipc/client");
const deleting = vi.mocked(client.deleteFolder);

beforeEach(() => {
  deleting.mockReset();
});

const WARNING =
  "This deletes the folder and the messages in it for good, from the mail server and from this device. A message that is also in another folder stays there";

/** A button that opens the panel, as a row's menu does, so the focus has a way back. */
function Host({
  name,
  onChanged,
  onReconnect,
}: {
  name: string;
  onChanged: () => void;
  onReconnect: () => void;
}) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>
        Opener
      </button>
      {open && (
        <DeleteFolder
          accountId="acc-1"
          email="zeta@example.com"
          signsIn="password"
          folderId="7"
          name={name}
          onChanged={onChanged}
          onReconnect={() => {
            setOpen(false);
            onReconnect();
          }}
          onClose={() => setOpen(false)}
        />
      )}
    </>
  );
}

function openDeleting(name: string) {
  const onChanged = vi.fn();
  const onReconnect = vi.fn();
  render(
    <I18nProvider initial="en">
      <Host name={name} onChanged={onChanged} onReconnect={onReconnect} />
    </I18nProvider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Opener" }));
  return { onChanged, onReconnect };
}

function field() {
  return screen.getByRole("textbox", { name: "Folder name" }) as HTMLInputElement;
}

function remove() {
  return screen.getByRole("button", { name: "Delete" }) as HTMLButtonElement;
}

function type(name: string) {
  fireEvent.change(field(), { target: { value: name } });
}

function send() {
  fireEvent.submit(field().closest("form")!);
}

/** A refusal from the core, as the bridge hands it over. */
function refused(code: string) {
  return { code, message: "", path: null };
}

describe("deleting a folder", () => {
  it("says what goes with it, and asks for its name set apart", () => {
    openDeleting("Projects 2026");

    // What goes, the request, and the name are what the panel is said to be about.
    expect(
      screen.getByRole("dialog", {
        name: "Delete folder",
        description: `${WARNING} To delete the folder, type its name Projects 2026`,
      }),
    ).toBeTruthy();
    // Named once, below, where it is typed from: not in the title as well.
    expect(screen.getByRole("heading").textContent).toBe("Delete folder");
    expect(screen.getByText(WARNING)).toBeTruthy();
    expect(screen.getByText("To delete the folder, type its name")).toBeTruthy();
    // On a line of its own, not inside the sentence and not as the field's grey hint.
    expect(screen.getByText("Projects 2026").tagName).toBe("P");
    expect(field().placeholder).toBe("");
    expect(remove().disabled).toBe(true);
  });

  it("lets the name shown be copied, and takes one longer than this application makes", () => {
    // Made elsewhere: a letter no keyboard here types, and more of them than a name made here.
    const name = `Projects⁠ ${"x".repeat(LONGEST_FOLDER_NAME)}`;
    openDeleting(name);

    expect(screen.getByText(name).hasAttribute("data-selectable")).toBe(true);
    // The field is the one bound that would stop a name typed or pasted at the core's length.
    expect(field().hasAttribute("maxlength")).toBe(false);
    type(name);

    expect(field().value).toBe(name);
    expect(remove().disabled).toBe(false);
  });

  it("is not pressed on a name that differs in any letter", () => {
    openDeleting("Projects 2026");

    type("Projects 2025");
    expect(remove().disabled).toBe(true);
    type("projects 2026");
    expect(remove().disabled).toBe(true);
    send();

    expect(deleting).not.toHaveBeenCalled();
  });

  it("takes the name with spaces around it, and with its letters composed either way", () => {
    openDeleting("Café");

    type(" Café ");

    expect(remove().disabled).toBe(false);
  });

  it("deletes it once its name is typed, and closes once the server has", async () => {
    deleting.mockResolvedValue(undefined);
    const { onChanged } = openDeleting("Projects 2026");
    type("Projects 2026");

    fireEvent.click(remove());

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(deleting).toHaveBeenCalledWith("acc-1", "7");
    expect(onChanged).toHaveBeenCalledTimes(1);
  });

  it("says the server is being asked, and can be neither cancelled nor left until it answers", () => {
    deleting.mockReturnValue(new Promise(() => {}));
    openDeleting("Projects 2026");
    type("Projects 2026");

    fireEvent.click(remove());
    send();
    fireEvent.click(remove());

    expect(screen.getByRole("status").textContent).toBe("Deleting the folder…");
    const cancel = screen.getByRole("button", { name: "Cancel" }) as HTMLButtonElement;
    expect(cancel.disabled).toBe(true);
    // Said and refused rather than disabled, which would drop the focus of whoever pressed it.
    expect(remove().getAttribute("aria-disabled")).toBe("true");
    expect(remove().disabled).toBe(false);
    fireEvent.keyDown(field(), { key: "Escape" });
    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(deleting).toHaveBeenCalledTimes(1);
  });

  it("says while messages are still on their way out of it, keeps the name typed, and reads the folders again", async () => {
    deleting.mockRejectedValue(refused("messagesStillLeaving"));
    const { onChanged } = openDeleting("Projects 2026");
    type("Projects 2026");

    fireEvent.click(remove());

    expect((await screen.findByRole("alert")).textContent).toBe(
      "Lyonoyl\u00a0Mail is still moving or deleting some messages from this folder. Try again in a moment",
    );
    expect(field().value).toBe("Projects 2026");
    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(onChanged).toHaveBeenCalledTimes(1);
  });

  it("says the server will not delete a folder with folders inside it", async () => {
    deleting.mockRejectedValue(refused("folderHoldsFolders"));
    const { onChanged } = openDeleting("Projects");
    type("Projects");

    fireEvent.click(remove());

    expect((await screen.findByRole("alert")).textContent).toBe(
      "This folder has other folders inside it. Delete those first, or rename them so they are no longer inside it",
    );
    // The folders inside it may be ones this device has not read: read again, they show.
    expect(onChanged).toHaveBeenCalledTimes(1);
  });

  it("says the server refused in the window's words, and reads the folders again", async () => {
    deleting.mockRejectedValue({
      code: "folderChangeRefused",
      message: "NO [NOPERM] Permission denied",
      path: null,
    });
    const { onChanged } = openDeleting("Projects 2026");
    type("Projects 2026");

    fireEvent.click(remove());

    expect((await screen.findByRole("alert")).textContent).toBe(
      "The mail server refused this change",
    );
    expect(screen.queryByText(/Permission denied/)).toBeNull();
    // A server that gives no reason says the same of a folder gone or a name taken on another
    // device: read again, the sidebar shows which.
    expect(onChanged).toHaveBeenCalledTimes(1);
  });

  it("offers the password again when the server would not take it", async () => {
    deleting.mockRejectedValue(refused("unauthorized"));
    const { onReconnect } = openDeleting("Projects 2026");
    type("Projects 2026");
    fireEvent.click(remove());

    expect((await screen.findByRole("alert")).textContent).toBe(
      "The server would not take the password for zeta@example.com",
    );
    fireEvent.click(screen.getByRole("button", { name: "Enter the password again" }));

    expect(onReconnect).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
