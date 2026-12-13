import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import {
  afterEach,
  beforeEach,
  describe,
  expect,
  it,
  type Mock,
  vi,
} from "vitest";

import { I18nProvider } from "@/shared/i18n";
import type { AboutDto } from "@/shared/ipc/generated/AboutDto";
import type { PreferencesDto } from "@/shared/ipc/generated/PreferencesDto";
import { askForAbout, putAboutAway } from "@/shared/ui/aboutAsked";

import { AboutWhenAsked } from "./AboutWhenAsked";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return {
    ...actual,
    onOpenAbout: vi.fn(),
    aboutThisCopy: vi.fn(),
    getPreferences: vi.fn(),
    openTheProjectPage: vi.fn(),
    lookForAnUpdate: vi.fn(),
  };
});

const { onOpenAbout, aboutThisCopy, getPreferences } = await import(
  "@/shared/ipc/client"
);
const menu = vi.mocked(onOpenAbout);
const told = vi.mocked(aboutThisCopy);
const stored = vi.mocked(getPreferences);

const RELEASE: AboutDto = {
  version: "1.2.3",
  updatesItself: true,
};

/** What the component gave the menu's event, so a test can choose the item. */
let chooseTheItem: (() => void) | null;
/** What stops the listener, so a test can see it was stopped. */
let stopped: Mock<() => void>;

function show() {
  return render(
    <I18nProvider initial="en">
      <AboutWhenAsked />
    </I18nProvider>,
  );
}

describe("the About panel, up when asked", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    chooseTheItem = null;
    stopped = vi.fn<() => void>();
    menu.mockImplementation((handle) => {
      chooseTheItem = handle;
      return Promise.resolve(stopped);
    });
    told.mockResolvedValue(RELEASE);
    stored.mockResolvedValue({ appIcon: "ember", welcomed: true } as PreferencesDto);
  });

  afterEach(() => {
    cleanup();
    act(() => putAboutAway());
  });

  it("draws nothing until somebody asks", async () => {
    show();

    await waitFor(() => expect(menu).toHaveBeenCalledTimes(1));
    expect(screen.queryByRole("dialog")).toBeNull();
    // Nothing is read for a panel nobody opened.
    expect(told).not.toHaveBeenCalled();
  });

  it("opens when the application menu's item is chosen", async () => {
    show();
    await waitFor(() => expect(chooseTheItem).not.toBeNull());

    act(() => chooseTheItem?.());

    expect(
      await screen.findByRole("dialog", { name: "Lyonoyl Mail" }),
    ).toBeTruthy();
  });

  it("opens when the settings ask for it", async () => {
    show();

    act(() => askForAbout());

    expect(await screen.findByRole("dialog")).toBeTruthy();
  });

  it("hands the panel the updates' look for a newer version", async () => {
    show();
    act(() => askForAbout());

    expect(await screen.findByRole("button", { name: "Check for updates" })).toBeTruthy();
  });

  it("asks nothing more when asked again while it is up", async () => {
    show();
    act(() => askForAbout());
    await screen.findByText("Version 1.2.3 · Apache License 2.0");

    act(() => askForAbout());
    act(() => chooseTheItem?.());

    expect(screen.getAllByRole("dialog")).toHaveLength(1);
    expect(told).toHaveBeenCalledTimes(1);
  });

  it("goes on Close, and reads the copy afresh when asked again", async () => {
    show();
    act(() => askForAbout());
    fireEvent.click(await screen.findByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).toBeNull();

    told.mockResolvedValue({ ...RELEASE, version: "1.2.4" });
    act(() => askForAbout());

    expect(await screen.findByText("Version 1.2.4 · Apache License 2.0")).toBeTruthy();
  });

  it("goes on Escape", async () => {
    show();
    act(() => askForAbout());
    const panel = await screen.findByRole("dialog");

    fireEvent.keyDown(panel, { key: "Escape" });

    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("stops hearing the menu once it is gone", async () => {
    const { unmount } = show();
    await waitFor(() => expect(menu).toHaveBeenCalledTimes(1));
    await act(async () => {});

    unmount();

    expect(stopped).toHaveBeenCalledTimes(1);
  });

  it("stops a listener that arrives after it is gone", async () => {
    let arrive: (stop: () => void) => void = () => {};
    menu.mockReturnValue(
      new Promise((resolve) => {
        arrive = resolve;
      }),
    );
    const { unmount } = show();
    unmount();

    await act(async () => arrive(stopped));

    expect(stopped).toHaveBeenCalledTimes(1);
  });

  it("still opens from the settings when the menu cannot reach the window", async () => {
    menu.mockRejectedValue(new Error("no menu"));
    show();
    await waitFor(() => expect(menu).toHaveBeenCalledTimes(1));

    act(() => askForAbout());

    expect(await screen.findByRole("dialog")).toBeTruthy();
  });
});
