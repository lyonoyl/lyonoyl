import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { I18nProvider } from "@/shared/i18n";
import { useAnyPanelUp } from "@/shared/ui/panelsUp";

import { ForgottenAttachment } from "./ForgottenAttachment";

/** A window with the question in it, saying whether it stands still behind what is up over it. */
function Window({
  onClosed = () => {},
  onSend = () => {},
  onAttach = () => {},
}: {
  onClosed?: () => void;
  onSend?: () => void;
  onAttach?: () => void;
}) {
  const covered = useAnyPanelUp();
  const [asking, setAsking] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setAsking(true)}>
        Send
      </button>
      <output>{covered ? "covered" : "open"}</output>
      <ForgottenAttachment
        asking={asking}
        onAttach={onAttach}
        onSend={onSend}
        onAnswered={() => setAsking(false)}
        onClosed={onClosed}
      />
    </>
  );
}

afterEach(() => vi.restoreAllMocks());

describe("the question about a file left behind", () => {
  it.each(["Send anyway", "Attach a file"])(
    "takes one press of %s, though the button is still there while it fades",
    async (name) => {
      // Drawn as in the application, where the question goes only once its animation has ended.
      const drawn = window.getComputedStyle.bind(window);
      vi.spyOn(window, "getComputedStyle").mockImplementation(
        (element) =>
          new Proxy(drawn(element), {
            get: (style, key) =>
              key === "animationName"
                ? `fading-${(element as HTMLElement).dataset?.state}`
                : (style as unknown as Record<PropertyKey, unknown>)[key],
          }),
      );
      const answered = vi.fn();
      render(
        <I18nProvider initial="en">
          <Window onSend={answered} onAttach={answered} />
        </I18nProvider>,
      );
      fireEvent.click(screen.getByRole("button", { name: "Send" }));
      const button = await screen.findByRole("button", { name });

      fireEvent.click(button);
      expect(button.isConnected, "it went at once, and nothing is tried").toBe(
        true,
      );
      fireEvent.click(button);

      expect(answered).toHaveBeenCalledTimes(1);
    },
  );

  it("covers the window while it is up, and tells of its going once it has gone", async () => {
    // Uncovered, the window would take `c` and Cmd+Z from under a question nobody has answered.
    const onClosed = vi.fn();
    const { unmount } = render(
      <I18nProvider initial="en">
        <Window onClosed={onClosed} />
      </I18nProvider>,
    );
    const said = () => document.querySelector("output")?.textContent;
    expect(said()).toBe("open");

    fireEvent.click(screen.getByRole("button", { name: "Send" }));
    await screen.findByRole("alertdialog");
    expect(said()).toBe("covered");
    expect(onClosed).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(said()).toBe("open"));
    await waitFor(() => expect(onClosed).toHaveBeenCalledTimes(1));

    act(() => unmount());
  });

  it("uncovers the window when the message it is about goes with it", async () => {
    const seen: boolean[] = [];
    function Covered() {
      seen.push(useAnyPanelUp());
      return null;
    }
    const shown = (asked: boolean) => (
      <I18nProvider initial="en">
        <Covered />
        {asked && (
          <ForgottenAttachment
            asking
            onAttach={() => {}}
            onSend={() => {}}
            onAnswered={() => {}}
            onClosed={() => {}}
          />
        )}
      </I18nProvider>
    );
    const { rerender } = render(shown(true));
    await screen.findByRole("alertdialog");
    expect(seen[seen.length - 1]).toBe(true);

    rerender(shown(false));

    await waitFor(() => expect(seen[seen.length - 1]).toBe(false));
  });
});
