import { act, render, waitFor } from "@testing-library/react";
import { StrictMode } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { MenuOnlyUnread } from "./MenuOnlyUnread";

vi.mock("@/shared/ipc/client", () => ({
  setMenuOnlyUnread: vi.fn(),
  onOnlyUnreadAsked: vi.fn(),
}));

const { setMenuOnlyUnread, onOnlyUnreadAsked } = await import(
  "@/shared/ipc/client"
);
const told = vi.mocked(setMenuOnlyUnread);
const listening = vi.mocked(onOnlyUnreadAsked);

beforeEach(() => {
  told.mockReset();
  told.mockResolvedValue(undefined);
  listening.mockReset();
  listening.mockResolvedValue(() => {});
});

/** Only Unread Messages chosen in the menu, as the core tells the window when it is. */
function chooseIt() {
  const heard = listening.mock.calls[listening.mock.calls.length - 1][0];
  act(() => heard());
}

describe("the View menu's Only Unread Messages", () => {
  it("is told that all mail is shown when the window opens, and that choosing it does something", () => {
    render(<MenuOnlyUnread on={false} offered onToggle={vi.fn()} />);

    expect(told).toHaveBeenCalledExactlyOnceWith(false, true);
  });

  it("is told when unread mail alone is shown, and only when that changes", () => {
    const { rerender } = render(<MenuOnlyUnread on={false} offered onToggle={vi.fn()} />);

    rerender(<MenuOnlyUnread on offered onToggle={vi.fn()} />);
    rerender(<MenuOnlyUnread on offered onToggle={vi.fn()} />);

    expect(told.mock.calls).toEqual([
      [false, true],
      [true, true],
    ]);
  });

  it("is greyed while the list is covered, and offered again once it is not", () => {
    const { rerender } = render(<MenuOnlyUnread on offered onToggle={vi.fn()} />);

    rerender(<MenuOnlyUnread on offered={false} onToggle={vi.fn()} />);
    rerender(<MenuOnlyUnread on offered onToggle={vi.fn()} />);

    expect(told.mock.calls).toEqual([
      [true, true],
      [true, false],
      [true, true],
    ]);
  });

  it("is greyed once the list has gone, keeping its mark", async () => {
    const { unmount } = render(<MenuOnlyUnread on offered onToggle={vi.fn()} />);

    unmount();
    await act(async () => {});

    expect(told).toHaveBeenLastCalledWith(true, false);
  });

  it("stays offered when it is drawn again at once, as strict mode draws it", async () => {
    render(
      <StrictMode>
        <MenuOnlyUnread on={false} offered onToggle={vi.fn()} />
      </StrictMode>,
    );
    await act(async () => {});

    expect(told).not.toHaveBeenCalledWith(false, false);
    expect(told).toHaveBeenLastCalledWith(false, true);
  });

  it("shows the other when it is chosen, by what the window would do now", async () => {
    const before = vi.fn();
    const now = vi.fn();
    const { rerender } = render(<MenuOnlyUnread on={false} offered onToggle={before} />);
    await waitFor(() => expect(listening).toHaveBeenCalled());

    rerender(<MenuOnlyUnread on={false} offered onToggle={now} />);
    chooseIt();

    expect(now).toHaveBeenCalledOnce();
    expect(before).not.toHaveBeenCalled();
    expect(listening).toHaveBeenCalledOnce();
  });

  it("changes nothing chosen as it was greyed, a moment before the menu heard", async () => {
    const toggle = vi.fn();
    const { rerender } = render(<MenuOnlyUnread on={false} offered onToggle={toggle} />);
    await waitFor(() => expect(listening).toHaveBeenCalled());

    rerender(<MenuOnlyUnread on={false} offered={false} onToggle={toggle} />);
    chooseIt();

    expect(toggle).not.toHaveBeenCalled();
  });

  it("stops listening once the window has gone", async () => {
    const stop = vi.fn();
    listening.mockResolvedValue(stop);
    const { unmount } = render(<MenuOnlyUnread on={false} offered onToggle={vi.fn()} />);
    await waitFor(() => expect(listening).toHaveBeenCalled());
    await act(async () => {});

    unmount();

    expect(stop).toHaveBeenCalledOnce();
  });

  it("stops listening that was still being set up when the window went", async () => {
    const stop = vi.fn();
    let listen: (stop: () => void) => void = () => {};
    listening.mockImplementation(
      () => new Promise<() => void>((resolve) => (listen = resolve)),
    );
    const { unmount } = render(<MenuOnlyUnread on={false} offered onToggle={vi.fn()} />);
    await waitFor(() => expect(listening).toHaveBeenCalled());

    unmount();
    await act(async () => listen(stop));

    expect(stop).toHaveBeenCalledOnce();
  });

  it("goes on without a menu bar that cannot be told or heard", async () => {
    told.mockRejectedValue(new Error("no menu bar"));
    listening.mockRejectedValue(new Error("no menu bar"));
    const { container, rerender, unmount } = render(
      <MenuOnlyUnread on={false} offered onToggle={vi.fn()} />,
    );

    rerender(<MenuOnlyUnread on offered onToggle={vi.fn()} />);
    await act(async () => {});
    expect(container.innerHTML).toBe("");
    unmount();
    await act(async () => {});

    expect(told).toHaveBeenCalledTimes(3);
  });
});
