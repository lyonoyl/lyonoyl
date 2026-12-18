import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { I18nProvider } from "@/shared/i18n";
import type { AboutDto } from "@/shared/ipc/generated/AboutDto";
import type { PreferencesDto } from "@/shared/ipc/generated/PreferencesDto";
import { appIconPicture } from "@/shared/ui/AppIcons";

import { About } from "./About";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return {
    ...actual,
    aboutThisCopy: vi.fn(),
    getPreferences: vi.fn(),
    openTheProjectPage: vi.fn(),
  };
});

const { aboutThisCopy, getPreferences, openTheProjectPage } = await import(
  "@/shared/ipc/client"
);
const told = vi.mocked(aboutThisCopy);
const stored = vi.mocked(getPreferences);
const opening = vi.mocked(openTheProjectPage);

const RELEASE: AboutDto = {
  version: "1.2.3",
  updatesItself: true,
};

/** What stands in for the look for a newer version, which the updates draw and the shell hands in. */
const CHECK = "The look for a newer version";

function show(onClose = vi.fn()) {
  render(
    <I18nProvider initial="en">
      <button type="button">What opened it</button>
      <About check={<p>{CHECK}</p>} onClose={onClose} />
    </I18nProvider>,
  );
  return onClose;
}

describe("the About panel", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    told.mockResolvedValue(RELEASE);
    stored.mockResolvedValue({ appIcon: "sky", welcomed: true } as PreferencesDto);
    opening.mockResolvedValue(undefined);
  });

  afterEach(() => {
    cleanup();
  });

  it("names the application and wears the picture chosen for it", async () => {
    show();

    const panel = await screen.findByRole("dialog", { name: "Lyonoyl\u00a0Mail" });
    await waitFor(() => expect(panel.querySelector("img")).not.toBeNull());
    const picture = panel.querySelector("img");
    expect(picture?.getAttribute("src")).toBe(appIconPicture("sky"));
    // The name beside it says what it is; the picture says nothing more to a screen reader.
    expect(picture?.getAttribute("alt")).toBe("");
  });

  it("wears the picture it is built with when the choice cannot be read", async () => {
    stored.mockRejectedValue(new Error("storage closed"));
    show();

    const panel = await screen.findByRole("dialog");
    await waitFor(() =>
      expect(panel.querySelector("img")?.getAttribute("src")).toBe(
        appIconPicture("ember"),
      ),
    );
  });

  it("names the version running and the license it is offered under, and no processor", async () => {
    show();

    expect(await screen.findByText("Version 1.2.3 · Apache License 2.0")).toBeTruthy();
    expect(screen.queryByText(/Apple silicon|Intel/)).toBeNull();
  });

  it("says what the application is, apart from its license", async () => {
    show();

    // Found by its text, which a text search reads with the name's unbroken space as a space.
    expect(
      await screen.findByText("The email client that respects your privacy"),
    ).toBeTruthy();
  });

  it("draws no version until the copy has said which it is, and none when it cannot", async () => {
    let refuse: (why: Error) => void = () => {};
    told.mockReturnValue(
      new Promise<AboutDto>((_, reject) => {
        refuse = reject;
      }),
    );
    show();
    await screen.findByRole("dialog");
    expect(screen.queryByText(/^Version/)).toBeNull();

    await act(async () => refuse(new Error("no answer")));

    expect(screen.queryByText(/^Version/)).toBeNull();
    expect(screen.queryByText(CHECK)).toBeNull();
    expect(screen.getByRole("button", { name: "Close" })).toBeTruthy();
  });

  it("shows the look for a newer version it is handed to a copy that updates itself", async () => {
    show();

    expect(await screen.findByText(CHECK)).toBeTruthy();
  });

  it("offers no look for a newer version to a copy that does not update itself", async () => {
    told.mockResolvedValue({ ...RELEASE, updatesItself: false });
    show();
    await screen.findByText("Version 1.2.3 · Apache License 2.0");
    await act(async () => {});

    expect(screen.queryByText(CHECK)).toBeNull();
    expect(screen.getByRole("button", { name: "Release notes" })).toBeTruthy();
  });

  it("offers no check while the welcome covers the window and the sidebar with it", async () => {
    stored.mockResolvedValue({ appIcon: "sky", welcomed: false } as PreferencesDto);
    show();
    await screen.findByText("Version 1.2.3 · Apache License 2.0");
    await waitFor(() => expect(stored).toHaveBeenCalled());
    await act(async () => {});

    expect(screen.queryByText(CHECK)).toBeNull();
    expect(screen.getByRole("button", { name: "Release notes" })).toBeTruthy();
  });

  it("offers no check when the settings cannot be read to say the welcome is over", async () => {
    stored.mockRejectedValue(new Error("storage closed"));
    show();
    await screen.findByText("Version 1.2.3 · Apache License 2.0");
    await act(async () => {});

    expect(screen.queryByText(CHECK)).toBeNull();
    expect(screen.getByRole("button", { name: "Release notes" })).toBeTruthy();
  });

  it("opens no page by being opened", async () => {
    show();

    expect(await screen.findByText(CHECK)).toBeTruthy();
    expect(opening).not.toHaveBeenCalled();
  });

  it("opens each of the project's pages by its name, and never by an address", async () => {
    show();
    await screen.findByRole("dialog");

    // Each link's name is its words once: the medium copy that holds the width is not read.
    const pages = [
      ["Release notes", "releaseNotes"],
      ["Source code", "source"],
      ["Donate", "donate"],
      ["Licenses", "licenses"],
      ["Terms of service", "terms"],
      ["Privacy policy", "privacy"],
    ] as const;
    for (const [words, page] of pages) {
      fireEvent.click(screen.getByRole("button", { name: words }));
      expect(opening).toHaveBeenLastCalledWith(page);
    }
    expect(opening).toHaveBeenCalledTimes(pages.length);
  });

  it("stays open once a page has opened, and when one would not", async () => {
    opening.mockRejectedValueOnce({ code: "internal", message: "", path: null });
    const closed = show();
    await screen.findByRole("dialog");

    fireEvent.click(screen.getByRole("button", { name: "Donate" }));
    await waitFor(() => expect(opening).toHaveBeenCalledTimes(1));

    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(closed).not.toHaveBeenCalled();
  });

  it("starts with the focus on Close, so one key leaves", async () => {
    show();
    await screen.findByRole("dialog");

    expect(document.activeElement).toBe(screen.getByRole("button", { name: "Close" }));
  });

  it("leaves on Close and on Escape", async () => {
    const closed = show();
    await screen.findByRole("dialog");

    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(closed).toHaveBeenCalledTimes(1);

    fireEvent.keyDown(screen.getByRole("button", { name: "Donate" }), {
      key: "Escape",
    });
    expect(closed).toHaveBeenCalledTimes(2);
  });

  it("leaves on Escape after Tab found nothing to go to and dropped the focus", async () => {
    // Nothing here is a field, and Tab with macOS's keyboard navigation as it ships moves only
    // between fields: it dropped the focus on the page, where Escape reached nobody.
    const closed = show();
    const root = (await screen.findByRole("dialog")).parentElement;

    (document.activeElement as HTMLElement).blur();
    await act(() => new Promise((landed) => setTimeout(landed)));

    expect(document.activeElement).toBe(root);
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
    expect(closed).toHaveBeenCalledTimes(1);
  });

  it("keeps the keys and the focus away from the window it covers", async () => {
    const heard = vi.fn();
    window.addEventListener("keydown", heard);
    try {
      show();
      const panel = await screen.findByRole("dialog");

      fireEvent.keyDown(panel, { key: "c" });
      expect(heard).not.toHaveBeenCalled();

      // Everything else in the document is out of reach while it is up.
      const opener = screen.getByRole("button", { name: "What opened it", hidden: true });
      expect(opener.closest("[inert]")).not.toBeNull();
    } finally {
      window.removeEventListener("keydown", heard);
    }
  });
});
