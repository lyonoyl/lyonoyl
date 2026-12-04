import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { createTranslator, describeError, I18nProvider } from "@/shared/i18n";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import type { MailLinksShownDto } from "@/shared/ipc/generated/MailLinksShownDto";
import type { MailLinksTakenDto } from "@/shared/ipc/generated/MailLinksTakenDto";
import { appIconPicture } from "@/shared/ui/AppIcons";
import { MailLinksRow } from "./MailLinksRow";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return { ...actual, mailLinksShown: vi.fn(), takeMailLinks: vi.fn() };
});

const client = await import("@/shared/ipc/client");
const reading = vi.mocked(client.mailLinksShown);
const taking = vi.mocked(client.takeMailLinks);

/** The product's name is kept on one line, by a space that does not break. */
const TAKE = "Make Lyonoyl\u00a0Mail the default";
const ICON = "data:image/tiff;base64,TU0AKg==";

const ELSEWHERE: MailLinksShownDto = {
  openedBy: { kind: "elsewhere", name: "Kappa Mail", icon: ICON },
  canTake: true,
};
const HERE: MailLinksShownDto = { openedBy: { kind: "here" }, canTake: true };

function show() {
  return render(
    <I18nProvider initial="en">
      <MailLinksRow appIcon="ember" />
    </I18nProvider>,
  );
}

/** The picture beside the name, if one is drawn. */
const picture = () => document.querySelector("img");
/** The mail glyph drawn in place of a picture the system did not give. */
const glyph = () => document.querySelector("svg");

beforeEach(() => {
  reading.mockReset();
  reading.mockResolvedValue(ELSEWHERE);
  taking.mockReset();
  taking.mockResolvedValue("done");
});

afterEach(cleanup);

describe("the settings' default email app", () => {
  it("names the application that opens email links, with its icon, and offers to make it this one", async () => {
    show();

    expect(await screen.findByText("Kappa Mail")).toBeTruthy();
    expect(screen.getByText("Default email app")).toBeTruthy();
    expect(picture()?.getAttribute("src")).toBe(ICON);
    // The name beside it says what the picture is: read aloud, it would say it twice.
    expect(picture()?.getAttribute("alt")).toBe("");
    expect(screen.getByRole("button", { name: TAKE })).toBeTruthy();
  });

  it("says when it is this one, with this one's icon and nothing to press", async () => {
    reading.mockResolvedValue(HERE);
    show();

    expect(await screen.findByText("Lyonoyl Mail")).toBeTruthy();
    expect(picture()?.getAttribute("src")).toBe(appIconPicture("ember"));
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("names another application in words of its own where the system gives no name, with a mail glyph for its picture", async () => {
    reading.mockResolvedValue({
      openedBy: { kind: "elsewhere", name: null, icon: null },
      canTake: true,
    });
    show();

    expect(await screen.findByText("Another app")).toBeTruthy();
    expect(picture()).toBeNull();
    expect(glyph()).not.toBeNull();
    expect(screen.getByRole("button", { name: TAKE })).toBeTruthy();
  });

  it("says when no application opens them", async () => {
    reading.mockResolvedValue({ openedBy: { kind: "nobody" }, canTake: true });
    show();

    expect(await screen.findByText("None")).toBeTruthy();
    // A state, not an application: beside a glyph it would read as the name of one.
    expect(picture()).toBeNull();
    expect(glyph()).toBeNull();
    expect(screen.getByRole("button", { name: TAKE })).toBeTruthy();
  });

  it("says when the system could not be asked, as a state with nothing to press", async () => {
    // The core offers nothing to press here: the asking would go to the same system.
    reading.mockResolvedValue({ openedBy: { kind: "unknown" }, canTake: false });
    show();

    expect(await screen.findByText("Unknown")).toBeTruthy();
    expect(picture()).toBeNull();
    expect(glyph()).toBeNull();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("offers nothing to press where this copy cannot ask for them", async () => {
    reading.mockResolvedValue({ ...ELSEWHERE, canTake: false });
    show();

    await screen.findByText("Kappa Mail");
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("offers nothing to press when the core cannot be asked at all", async () => {
    reading.mockRejectedValue({ code: "internal", message: "", path: null });
    show();

    expect(await screen.findByText("Unknown")).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("reads the system again after the button, and offers nothing once the links come here", async () => {
    show();
    fireEvent.click(await screen.findByRole("button", { name: TAKE }));
    reading.mockResolvedValue(HERE);

    expect(await screen.findByText("Lyonoyl Mail")).toBeTruthy();
    expect(taking).toHaveBeenCalledTimes(1);
    expect(reading).toHaveBeenCalledTimes(2);
    expect(screen.queryByRole("button")).toBeNull();
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("says where the choice is made when the system opened its own page for it", async () => {
    taking.mockResolvedValue("askedTheSystem");
    show();
    fireEvent.click(await screen.findByRole("button", { name: TAKE }));

    expect((await screen.findByRole("status")).textContent).toBe(
      "To finish, choose Lyonoyl\u00a0Mail for email in Windows Settings",
    );
  });

  it("says the links did not come here when the system refused", async () => {
    taking.mockResolvedValue("refused");
    show();
    fireEvent.click(await screen.findByRole("button", { name: TAKE }));

    expect((await screen.findByRole("status")).textContent).toBe(
      "Lyonoyl\u00a0Mail did not become your default email app",
    );
    expect(screen.getByRole("button", { name: TAKE })).toBeTruthy();
  });

  it("says what went wrong when the answer could not be had", async () => {
    const failure: CommandError = {
      code: "storageUnavailable",
      message: "",
      path: null,
    };
    taking.mockRejectedValue(failure);
    show();
    fireEvent.click(await screen.findByRole("button", { name: TAKE }));

    expect((await screen.findByRole("alert")).textContent).toBe(
      describeError(failure, createTranslator("en")),
    );
  });

  it("shuts the button while the answer is on its way", async () => {
    let settle: (taken: MailLinksTakenDto) => void = () => {};
    taking.mockReturnValue(
      new Promise((resolve) => {
        settle = resolve;
      }),
    );
    show();
    const take = await screen.findByRole("button", { name: TAKE });

    fireEvent.click(take);
    fireEvent.click(take);

    expect((take as HTMLButtonElement).disabled).toBe(true);
    expect(taking).toHaveBeenCalledTimes(1);
    await act(async () => settle("done"));
  });

  it("reads the system again when the window comes forward, and lets go of what it said once the links come here", async () => {
    taking.mockResolvedValue("askedTheSystem");
    show();
    fireEvent.click(await screen.findByRole("button", { name: TAKE }));
    await screen.findByRole("status");

    reading.mockResolvedValue(HERE);
    act(() => {
      window.dispatchEvent(new Event("focus"));
    });

    expect(await screen.findByText("Lyonoyl Mail")).toBeTruthy();
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
  });

  it("stops reading the system once the settings close", async () => {
    const { unmount } = show();
    await screen.findByText("Kappa Mail");

    unmount();
    window.dispatchEvent(new Event("focus"));

    expect(reading).toHaveBeenCalledTimes(1);
  });
});
