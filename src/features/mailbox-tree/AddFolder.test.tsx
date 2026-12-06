import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { LONGEST_FOLDER_NAME } from "@/entities/folder";
import { I18nProvider } from "@/shared/i18n";
import type { SignInDto } from "@/shared/ipc/generated/SignInDto";
import { AddFolder } from "./AddFolder";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return { ...actual, makeFolder: vi.fn() };
});

const client = await import("@/shared/ipc/client");
const making = vi.mocked(client.makeFolder);

beforeEach(() => {
  making.mockReset();
});

/** A button that opens the panel, as a row's menu does, so the focus has a way back. */
function Host({
  onChanged,
  onReconnect,
  signsIn,
}: {
  onChanged: () => void;
  onReconnect: () => void;
  signsIn: SignInDto;
}) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>
        Opener
      </button>
      {open && (
        <AddFolder
          accountId="acc-2"
          email="kappa@example.net"
          signsIn={signsIn}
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

function openMaking(signsIn: SignInDto = "password") {
  const onChanged = vi.fn();
  const onReconnect = vi.fn();
  render(
    <I18nProvider initial="en">
      <Host onChanged={onChanged} onReconnect={onReconnect} signsIn={signsIn} />
    </I18nProvider>,
  );
  fireEvent.click(screen.getByRole("button", { name: "Opener" }));
  return { onChanged, onReconnect };
}

function field() {
  return screen.getByRole("textbox", { name: "Folder name" }) as HTMLInputElement;
}

function create() {
  return screen.getByRole("button", { name: "Create" }) as HTMLButtonElement;
}

function cancel() {
  return screen.getByRole("button", { name: "Cancel" }) as HTMLButtonElement;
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

describe("making a folder", () => {
  it("makes it in the account it names, under the name typed, and closes once the server has it", async () => {
    making.mockResolvedValue(undefined);
    const { onChanged } = openMaking();

    // The account is said with the panel, not only shown in it.
    expect(
      screen.getByRole("dialog", {
        name: "New folder",
        description: "In kappa@example.net",
      }),
    ).toBeTruthy();
    type("Receipts");
    fireEvent.click(create());

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(making).toHaveBeenCalledWith("acc-2", "Receipts");
    expect(onChanged).toHaveBeenCalledTimes(1);
  });

  it("asks nothing while the name is blank or only spaces", () => {
    openMaking();
    expect(create().disabled).toBe(true);

    type("   ");
    send();

    expect(create().disabled).toBe(true);
    expect(making).not.toHaveBeenCalled();
    expect(screen.getByRole("dialog")).toBeTruthy();
  });

  it("takes a name no longer than the core does", () => {
    openMaking();

    // The core counts characters and the field counts halves of the ones beyond the first plane,
    // so nothing the field lets through is refused for its length.
    expect(field().maxLength).toBe(LONGEST_FOLDER_NAME);
  });

  it("says the server is being asked, and can be neither cancelled nor left until it answers", async () => {
    let answer: (value: undefined) => void = () => {};
    making.mockReturnValue(
      new Promise((resolve) => {
        answer = resolve;
      }),
    );
    const { onChanged } = openMaking();
    expect(screen.getByRole("status").textContent).toBe("");
    type("Receipts");

    fireEvent.click(create());
    fireEvent.click(create());

    expect(screen.getByRole("status").textContent).toBe("Creating the folder…");
    expect(cancel().disabled).toBe(true);
    expect(create().getAttribute("aria-disabled")).toBe("true");
    expect(create().disabled).toBe(false);
    expect(making).toHaveBeenCalledTimes(1);
    fireEvent.keyDown(field(), { key: "Escape" });
    fireEvent.click(cancel());
    expect(screen.getByRole("dialog")).toBeTruthy();

    answer(undefined);

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(onChanged).toHaveBeenCalledTimes(1);
  });

  it("says a name the account already has is taken, keeps what was typed, and reads the folders again", async () => {
    making.mockRejectedValue(refused("folderNameTaken"));
    const { onChanged } = openMaking();
    type("Receipts");
    fireEvent.click(create());

    expect((await screen.findByRole("alert")).textContent).toBe(
      "This account already has a folder with that name",
    );
    expect(field().value).toBe("Receipts");
    expect(screen.getByRole("dialog")).toBeTruthy();
    // The server knows a folder the sidebar does not show: it is read again, so it shows.
    expect(onChanged).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("status").textContent).toBe("");
    expect(cancel().disabled).toBe(false);
  });

  it("reads the folders again when the server did not say whether it made the folder", async () => {
    making.mockRejectedValue(refused("folderChangeNotConfirmed"));
    const { onChanged } = openMaking();
    type("Receipts");
    fireEvent.click(create());

    expect((await screen.findByRole("alert")).textContent).toBe(
      "The mail server did not confirm this change. Try again in a moment",
    );
    expect(onChanged).toHaveBeenCalledTimes(1);
  });

  it("says a name holding a character no folder name may hold is refused for that", async () => {
    making.mockRejectedValue(refused("folderNameUnwritable"));
    const { onChanged } = openMaking();
    type("Receipts");
    fireEvent.click(create());

    expect((await screen.findByRole("alert")).textContent).toBe(
      "This name contains a tab or another invisible character that a folder name cannot have. Type the name again",
    );
    expect(onChanged).not.toHaveBeenCalled();
  });

  it("says the server could not be reached, not that the name is wrong, and reads nothing again", async () => {
    making.mockRejectedValue(refused("offline"));
    const { onChanged } = openMaking();
    type("Receipts");
    fireEvent.click(create());

    expect((await screen.findByRole("alert")).textContent).toBe(
      "The mail server could not be reached",
    );
    expect(onChanged).not.toHaveBeenCalled();
    expect(screen.queryByRole("button", { name: "Enter the password again" })).toBeNull();
  });

  it("offers the password again when the server would not take it, and closes to ask for it", async () => {
    making.mockRejectedValue(refused("unauthorized"));
    const { onChanged, onReconnect } = openMaking();
    type("Receipts");
    fireEvent.click(create());

    expect((await screen.findByRole("alert")).textContent).toBe(
      "The server would not take the password for kappa@example.net",
    );
    fireEvent.click(screen.getByRole("button", { name: "Enter the password again" }));

    expect(onReconnect).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(onChanged).not.toHaveBeenCalled();
  });

  it("offers the password again when this device has none for the account", async () => {
    making.mockRejectedValue(refused("credentialsMissing"));
    openMaking();
    type("Receipts");
    fireEvent.click(create());

    expect((await screen.findByRole("alert")).textContent).toBe(
      "kappa@example.net has no stored password",
    );
    expect(screen.getByRole("button", { name: "Enter the password again" })).toBeTruthy();
  });

  it.each(["unauthorized", "credentialsMissing"] as const)(
    "asks an account signed in through the browser to sign in again rather than for a password (%s)",
    async (code) => {
      making.mockRejectedValue(refused(code));
      const { onReconnect } = openMaking("google");
      type("Receipts");
      fireEvent.click(create());

      expect((await screen.findByRole("alert")).textContent).toBe(
        "kappa@example.net is no longer signed in",
      );
      expect(
        screen.queryByRole("button", { name: "Enter the password again" }),
      ).toBeNull();
      fireEvent.click(screen.getByRole("button", { name: "Sign in again" }));

      expect(onReconnect).toHaveBeenCalledTimes(1);
    },
  );

  it("says something went wrong inside the app when the bridge itself fails", async () => {
    making.mockRejectedValue(new Error("the bridge is down"));
    openMaking();
    type("Receipts");
    fireEvent.click(create());

    expect((await screen.findByRole("alert")).textContent).toBe(
      "Something went wrong inside the app",
    );
  });

  it("asks once however often it is pressed before the server answers", () => {
    making.mockReturnValue(new Promise(() => {}));
    openMaking();
    type("Receipts");

    send();
    send();

    expect(making).toHaveBeenCalledTimes(1);
  });

  it("closes on Escape and asks nothing", () => {
    openMaking();
    type("Receipts");

    fireEvent.keyDown(field(), { key: "Escape" });

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(making).not.toHaveBeenCalled();
  });
});
