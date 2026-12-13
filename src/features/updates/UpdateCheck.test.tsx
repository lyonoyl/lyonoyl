import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { I18nProvider } from "@/shared/i18n";
import type { OfferedDto } from "@/shared/ipc/generated/OfferedDto";

import { onHandedToTheStrip, sayWhatTheStripOffers } from "./stripOffer";
import { UpdateCheck } from "./UpdateCheck";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return { ...actual, lookForAnUpdate: vi.fn() };
});

const { lookForAnUpdate } = await import("@/shared/ipc/client");
const looking = vi.mocked(lookForAnUpdate);

const OFFERED: OfferedDto = {
  version: "2.0.0",
  bytes: 42_000_000,
  notes: { en: "what changed" },
};

function show() {
  return render(
    <I18nProvider initial="en">
      <UpdateCheck />
    </I18nProvider>,
  );
}

describe("the About panel's line about updates", () => {
  /** What reached the strip, which every test stands in for, so nothing found waits for the next. */
  let handed: OfferedDto[];
  let stopTaking: () => void;

  beforeEach(() => {
    vi.clearAllMocks();
    handed = [];
    stopTaking = onHandedToTheStrip((offered) => handed.push(offered));
  });

  afterEach(() => {
    cleanup();
    stopTaking();
    sayWhatTheStripOffers(null);
  });

  it("asks nothing until somebody presses", async () => {
    looking.mockResolvedValue(null);
    show();

    expect(
      await screen.findByRole("button", { name: "Check for updates" }),
    ).toBeTruthy();
    expect(looking).not.toHaveBeenCalled();
  });

  it("asks aloud, and says so with a sign until the answer", async () => {
    let answer: (offered: OfferedDto | null) => void = () => {};
    looking.mockReturnValue(
      new Promise((resolve) => {
        answer = resolve;
      }),
    );
    show();

    fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));

    const waiting = screen.getByRole("button", {
      name: "Checking for updates…",
    });
    expect(waiting.getAttribute("aria-busy")).toBe("true");
    // A press asked by a person, which a failure answers rather than hides.
    expect(looking).toHaveBeenCalledWith(true);

    // A second press while it waits asks nothing more.
    fireEvent.click(waiting);
    expect(looking).toHaveBeenCalledTimes(1);

    await act(async () => answer(null));
  });

  it("says Lyonoyl Mail is up to date when nothing newer is out, and can ask again", async () => {
    looking.mockResolvedValue(null);
    show();

    fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));

    expect(
      (await screen.findByRole("status")).textContent,
    ).toBe("Lyonoyl\u00a0Mail is up to date");
    expect(handed).toEqual([]);
    fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    await waitFor(() => expect(looking).toHaveBeenCalledTimes(2));
  });

  it("says plainly when it could not check, and offers to try again", async () => {
    looking.mockRejectedValueOnce({ code: "offline", message: "", path: null });
    looking.mockResolvedValueOnce(null);
    show();

    fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));

    expect((await screen.findByRole("alert")).textContent).toBe(
      "Lyonoyl\u00a0Mail could not check for updates",
    );
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(
      (await screen.findByRole("status")).textContent,
    ).toBe("Lyonoyl\u00a0Mail is up to date");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("hands what it found to the strip, and says where to install it", async () => {
    looking.mockResolvedValue(OFFERED);
    show();

    fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));

    expect((await screen.findByRole("status")).textContent).toBe(
      "Version 2.0.0 is out — install it from the sidebar",
    );
    expect(handed).toEqual([OFFERED]);
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("keeps the focus in the panel when the line takes the button's place", async () => {
    looking.mockResolvedValue(OFFERED);
    show();
    const button = screen.getByRole("button", { name: "Check for updates" });
    button.focus();

    fireEvent.click(button);

    const line = await screen.findByRole("status");
    expect(document.activeElement).toBe(line);
  });

  it("hands what it found to the strip even when the panel has gone", async () => {
    let answer: (offered: OfferedDto | null) => void = () => {};
    looking.mockReturnValue(
      new Promise((resolve) => {
        answer = resolve;
      }),
    );
    const { unmount } = show();
    fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    unmount();

    await act(async () => answer(OFFERED));

    expect(handed).toEqual([OFFERED]);
  });

  it("names what the strip offers instead of offering to look again", () => {
    sayWhatTheStripOffers({ at: "offering", version: "1.9.0" });
    show();

    expect(screen.getByRole("status").textContent).toBe(
      "Version 1.9.0 is out — install it from the sidebar",
    );
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("says nothing while the strip installs one, which says everything", () => {
    sayWhatTheStripOffers({ at: "installing", version: "1.9.0" });
    const { container } = show();

    expect(container.textContent).toBe("");
  });

  it("offers to look again once the strip has nothing more to say", () => {
    sayWhatTheStripOffers({ at: "offering", version: "1.9.0" });
    show();

    act(() => sayWhatTheStripOffers(null));

    expect(
      screen.getByRole("button", { name: "Check for updates" }),
    ).toBeTruthy();
  });
});
