import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { SendButton } from "./SendButton";

function shown(ready: boolean, waiting: boolean) {
  const onSubmit = vi.fn((event: { preventDefault: () => void }) => event.preventDefault());
  render(
    <form onSubmit={onSubmit}>
      <SendButton ready={ready} waiting={waiting}>
        Delete
      </SendButton>
    </form>,
  );
  return {
    button: screen.getByRole("button", { name: "Delete" }) as HTMLButtonElement,
    onSubmit,
  };
}

describe("a panel's send button", () => {
  it("cannot be pressed until what it sends is complete", () => {
    const { button, onSubmit } = shown(false, false);

    fireEvent.click(button);

    expect(button.disabled).toBe(true);
    expect(onSubmit).not.toHaveBeenCalled();
  });

  it("sends, and says nothing against it, once what it sends is complete", () => {
    const { button, onSubmit } = shown(true, false);

    fireEvent.click(button);

    expect(button.disabled).toBe(false);
    expect(button.getAttribute("aria-disabled")).toBeNull();
    expect(onSubmit).toHaveBeenCalledTimes(1);
  });

  it("says it cannot be pressed while the answer is on its way, but keeps the focus it has", () => {
    // Disabled under the focus of whoever pressed it, it would drop the focus to the document,
    // out of the panel, and the next key would go to whatever is behind it.
    const { button } = shown(true, true);
    button.focus();

    expect(button.getAttribute("aria-disabled")).toBe("true");
    expect(button.disabled).toBe(false);
    expect(document.activeElement).toBe(button);
  });
});
