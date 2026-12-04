import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { I18nProvider, useI18n } from "@/shared/i18n";

import { ListFoot } from "./ListFoot";

vi.mock("@/shared/ipc/client", () => ({
  setMenuOnlyUnread: vi.fn(),
  onOnlyUnreadAsked: vi.fn(),
}));

const { setMenuOnlyUnread, onOnlyUnreadAsked } = await import(
  "@/shared/ipc/client"
);
const menuChecks = vi.mocked(setMenuOnlyUnread);
const menuAsks = vi.mocked(onOnlyUnreadAsked);

beforeEach(() => {
  menuChecks.mockReset();
  menuChecks.mockResolvedValue(undefined);
  menuAsks.mockReset();
  menuAsks.mockResolvedValue(() => {});
});

/** The strip, showing all mail or unread mail alone, with what pressing its control asks for. */
function renderFoot(unreadOnly: boolean, covered = false) {
  const asked = vi.fn();
  function Foot() {
    const { t } = useI18n();
    return (
      <ListFoot unreadOnly={unreadOnly} onUnreadOnly={asked} covered={covered} t={t} />
    );
  }
  render(
    <I18nProvider initial="en">
      <Foot />
    </I18nProvider>,
  );
  return asked;
}

describe("the strip at the foot of the list", () => {
  it("offers to show unread mail alone while all of it is shown", () => {
    const asked = renderFoot(false);

    fireEvent.click(screen.getByRole("button", { name: "Show only unread messages" }));

    expect(asked).toHaveBeenCalledExactlyOnceWith(true);
  });

  it("offers to show all mail again while unread mail alone is shown", () => {
    const asked = renderFoot(true);

    fireEvent.click(screen.getByRole("button", { name: "Show all messages" }));

    expect(asked).toHaveBeenCalledExactlyOnceWith(false);
  });

  it("keeps the View menu's Only Unread Messages in step, and does what it asks", async () => {
    const asked = renderFoot(true);
    await waitFor(() => expect(menuAsks).toHaveBeenCalled());

    act(() => menuAsks.mock.calls[0][0]());

    expect(menuChecks).toHaveBeenCalledExactlyOnceWith(true, true);
    expect(asked).toHaveBeenCalledExactlyOnceWith(false);
  });

  it("greys the View menu's Only Unread Messages while the list is covered", async () => {
    const asked = renderFoot(false, true);
    await waitFor(() => expect(menuAsks).toHaveBeenCalled());

    act(() => menuAsks.mock.calls[0][0]());

    expect(menuChecks).toHaveBeenCalledExactlyOnceWith(false, false);
    expect(asked).not.toHaveBeenCalled();
  });

  it("says what pressing it does in the hint under the pointer, above it, and nowhere in the strip", async () => {
    renderFoot(false);
    const button = screen.getByRole("button", { name: "Show only unread messages" });
    expect(button.textContent).toBe("");
    expect(button.getAttribute("title")).toBeNull();

    fireEvent.pointerEnter(button);

    expect((await screen.findByRole("tooltip")).textContent).toBe(
      "Show only unread messages",
    );
    expect(
      document
        .querySelector("[data-slot=tooltip-content]")
        ?.getAttribute("data-side"),
    ).toBe("top");
  });
});
