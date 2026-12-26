import { act, render } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { PrintKey } from "./PrintKey";

/** A key pressed over the window, and whether the window kept it from the web view. */
function press(
  key: string,
  code: string,
  { meta = false, ctrl = false, shift = false } = {},
): boolean {
  const event = new KeyboardEvent("keydown", {
    key,
    code,
    metaKey: meta,
    ctrlKey: ctrl,
    shiftKey: shift,
    bubbles: true,
    cancelable: true,
  });
  act(() => {
    window.dispatchEvent(event);
  });
  return event.defaultPrevented;
}

describe("PrintKey", () => {
  it("keeps the key for printing from the web view, which would print the window itself", () => {
    render(<PrintKey />);

    expect(press("p", "KeyP", { ctrl: true })).toBe(true);
    expect(press("p", "KeyP", { meta: true })).toBe(true);
  });

  it("keeps the same key with Shift, which goes straight to the system's dialog on Windows", () => {
    render(<PrintKey />);

    expect(press("P", "KeyP", { ctrl: true, shift: true })).toBe(true);
  });

  it("leaves every other key as it was", () => {
    render(<PrintKey />);

    expect(press("p", "KeyP")).toBe(false);
    expect(press("z", "KeyZ", { meta: true })).toBe(false);
    expect(press("r", "KeyR", { ctrl: true })).toBe(false);
  });

  it("keeps nothing once it has gone", () => {
    const { unmount } = render(<PrintKey />);

    unmount();

    expect(press("p", "KeyP", { ctrl: true })).toBe(false);
  });
});
