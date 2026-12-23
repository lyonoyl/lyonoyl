import { act, fireEvent, render, screen } from "@testing-library/react";
import { useState, type ReactNode } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { FocusFallback } from "./focusFallback";
import { Panel } from "./Panel";
import { useAnyPanelUp } from "./panelsUp";

afterEach(() => {
  document.body.querySelectorAll("[data-left-inert]").forEach((left) => left.remove());
});

/** An opener beside the panel, as a row's menu is, so the focus has somewhere to come back to. */
function Host({
  busy = false,
  describedBy,
  onCancel,
}: {
  busy?: boolean;
  describedBy?: string;
  onCancel?: () => void;
}) {
  const [open, setOpen] = useState(false);
  // The opener taken out while the panel is up, as a folder's row is when the folder goes.
  const [gone, setGone] = useState(false);
  return (
    <>
      {!gone && (
        <button type="button" onClick={() => setOpen(true)}>
          Opener
        </button>
      )}
      {open && (
        <Panel
          title="Rename folder"
          describedBy={describedBy}
          busy={busy}
          onCancel={() => {
            onCancel?.();
            setOpen(false);
          }}
          onSubmit={() => {}}
        >
          <p id="about">The folder is renamed on the mail server</p>
          <input aria-label="Folder name" defaultValue="Projects" />
          <button type="button" onClick={() => setOpen(false)}>
            Close
          </button>
          <button type="button" onClick={() => setGone(true)}>
            Take the opener away
          </button>
        </Panel>
      )}
    </>
  );
}

function open(host: ReactNode) {
  const view = render(host);
  const opener = screen.getByRole("button", { name: "Opener" });
  opener.focus();
  fireEvent.click(opener);
  return { ...view, opener };
}

function field() {
  return screen.getByRole("textbox", { name: "Folder name" });
}

/** What the window reads of the panels over it. */
function Covered() {
  return useAnyPanelUp() ? <p>The window is covered</p> : null;
}

describe("a panel over the window", () => {
  it("starts the typing in its field, and gives the focus back to what opened it on Escape", () => {
    const onCancel = vi.fn();
    const { opener } = open(<Host onCancel={onCancel} />);

    expect(document.activeElement).toBe(field());
    fireEvent.keyDown(field(), { key: "Escape" });

    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(opener);
  });

  it("stays on an Escape that takes back an input method's half-typed text", () => {
    const onCancel = vi.fn();
    open(<Host onCancel={onCancel} />);

    // The input method takes the key back for its own string: it is not kept from it.
    expect(fireEvent.keyDown(field(), { key: "Escape", isComposing: true })).toBe(true);
    expect(fireEvent.keyDown(field(), { key: "Escape", keyCode: 229 })).toBe(true);

    expect(onCancel).not.toHaveBeenCalled();
    expect(screen.getByRole("dialog")).toBeTruthy();
  });

  it("takes Escape for itself, so the field it is pressed in keeps what is typed", () => {
    // The name field is a search field to the engine, which empties one on Escape: the name typed
    // would go with a press that meant only to leave, or that does nothing while the panel waits.
    const onCancel = vi.fn();
    open(<Host onCancel={onCancel} />);

    expect(fireEvent.keyDown(field(), { key: "Escape" })).toBe(false);
    expect(onCancel).toHaveBeenCalledTimes(1);
  });

  it("stays on Escape while what it asked is on its way", () => {
    const onCancel = vi.fn();
    open(<Host busy onCancel={onCancel} />);

    // Kept from the field all the same, which would empty itself on it.
    expect(fireEvent.keyDown(field(), { key: "Escape" })).toBe(false);

    expect(onCancel).not.toHaveBeenCalled();
    expect(screen.getByRole("dialog")).toBeTruthy();
  });

  it("keeps the focus and the keys away from the window it covers, and gives them back as they were", () => {
    const already = document.createElement("div");
    already.setAttribute("inert", "");
    already.setAttribute("data-left-inert", "");
    document.body.append(already);
    const heard = vi.fn();
    window.addEventListener("keydown", heard);
    const { container } = open(<Host />);

    // The window behind is inert: Tab finds nothing in it to move to.
    expect(container.hasAttribute("inert")).toBe(true);
    expect(screen.getByRole("dialog").closest("[inert]")).toBeNull();
    fireEvent.keyDown(field(), { key: "c" });
    expect(heard).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Close" }));

    expect(container.hasAttribute("inert")).toBe(false);
    // What was inert before the panel came is not the panel's to give back.
    expect(already.hasAttribute("inert")).toBe(true);
    window.removeEventListener("keydown", heard);
  });

  it("puts the typing in its field without scrolling, so a panel taller than the window opens at its top", () => {
    const focusing = vi.spyOn(HTMLElement.prototype, "focus");
    open(<Host />);

    const asked = focusing.mock.contexts.indexOf(field());
    expect(document.activeElement).toBe(field());
    expect(asked, "the field was never given the focus").toBeGreaterThanOrEqual(0);
    expect(focusing.mock.calls[asked]).toEqual([{ preventScroll: true }]);
    focusing.mockRestore();
  });

  it("covers the window while it is up, and nothing once it goes", () => {
    render(
      <>
        <Host />
        <Covered />
      </>,
    );
    expect(screen.queryByText("The window is covered")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Opener" }));
    expect(screen.getByText("The window is covered")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(screen.queryByText("The window is covered")).toBeNull();
  });

  it("leaves the window covered while another panel is still up", () => {
    render(
      <>
        <Host />
        <Host />
        <Covered />
      </>,
    );
    const [first, second] = screen.getAllByRole("button", { name: "Opener" });
    fireEvent.click(first);
    fireEvent.click(second);

    fireEvent.click(screen.getAllByRole("button", { name: "Close" })[1]);
    expect(screen.getByText("The window is covered")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(screen.queryByText("The window is covered")).toBeNull();
  });

  it("holds the focus itself where a press lands outside its controls, and keeps the keys", () => {
    // An engine gives a press the nearest thing around it that takes the focus. Were that nothing
    // in the panel, the focus would go to the document, and the next key to the window behind.
    const heard = vi.fn();
    window.addEventListener("keydown", heard);
    open(<Host />);
    const words = screen.getByText("The folder is renamed on the mail server");

    // What the engine gives the focus to on a press on the panel's words.
    const takes = words.closest<HTMLElement>(
      "[tabindex], a[href], button, input, select, textarea",
    );
    takes?.focus();
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "c" });

    expect(takes, "nothing in the panel takes the focus from a press").not.toBeNull();
    expect(document.activeElement).toBe(takes);
    expect(heard).not.toHaveBeenCalled();
    window.removeEventListener("keydown", heard);
  });

  it("takes the focus back where it fell out onto nothing, and keeps Escape", async () => {
    // Tab with macOS's keyboard navigation as it ships moves only between fields: from a panel
    // holding only buttons it finds nowhere to go and drops the focus on the page, where Escape
    // reached nobody and the panel stayed up.
    const cancelled = vi.fn();
    open(<Host onCancel={cancelled} />);
    const root = screen.getByRole("dialog").parentElement;

    (document.activeElement as HTMLElement).blur();
    await act(() => new Promise((landed) => setTimeout(landed)));

    expect(document.activeElement).toBe(root);
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
    expect(cancelled).toHaveBeenCalledTimes(1);
  });

  it("leaves the focus in what one of its fields draws outside it", async () => {
    // A list a field opens is drawn at the end of the page rather than inside the panel, after the
    // rest of the page was stilled, and the focus going into it is going where it was sent.
    open(<Host />);
    const list = document.createElement("button");
    list.setAttribute("data-left-inert", "");
    document.body.append(list);

    list.focus();
    await act(() => new Promise((landed) => setTimeout(landed)));

    expect(document.activeElement).toBe(list);
  });

  it("is described by what its own sentences say it is about", () => {
    open(<Host describedBy="about" />);

    expect(
      screen.getByRole("dialog", {
        name: "Rename folder",
        description: "The folder is renamed on the mail server",
      }),
    ).toBeTruthy();
  });

  it("puts the focus where the window says when what opened it is gone", () => {
    const fallback = vi.fn();
    render(
      <FocusFallback value={fallback}>
        <Host />
      </FocusFallback>,
    );
    const opener = screen.getByRole("button", { name: "Opener" });
    opener.focus();
    fireEvent.click(opener);
    fireEvent.click(screen.getByRole("button", { name: "Take the opener away" }));
    expect(opener.isConnected).toBe(false);

    fireEvent.click(screen.getByRole("button", { name: "Close" }));

    expect(fallback).toHaveBeenCalledTimes(1);
  });

  it("asks for nothing when what opened it is still there", () => {
    const fallback = vi.fn();
    render(
      <FocusFallback value={fallback}>
        <Host />
      </FocusFallback>,
    );
    const opener = screen.getByRole("button", { name: "Opener" });
    opener.focus();
    fireEvent.click(opener);

    act(() => {
      fireEvent.click(screen.getByRole("button", { name: "Close" }));
    });

    expect(fallback).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(opener);
  });

  it("takes the focus itself where it holds no field, on none of its buttons, and keeps Escape", () => {
    // Left on the control it was opened from, the focus stayed outside the panel, inert behind
    // it, where Escape reached nobody; and on a button, a key would press what nobody chose.
    function Buttons({ onCancel }: { onCancel: () => void }) {
      const [open, setOpen] = useState(false);
      return (
        <>
          <button type="button" onClick={() => setOpen(true)}>
            Opener
          </button>
          {open && (
            <Panel
              title="Not updating"
              onCancel={() => {
                onCancel();
                setOpen(false);
              }}
              onSubmit={() => {}}
            >
              <button type="button">Try again</button>
              <button type="submit">Close</button>
            </Panel>
          )}
        </>
      );
    }
    const onCancel = vi.fn();
    const { opener } = open(<Buttons onCancel={onCancel} />);

    const panel = screen.getByRole("dialog").parentElement;
    expect(document.activeElement).toBe(panel);
    fireEvent.keyDown(panel!, { key: "Escape" });

    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(document.activeElement).toBe(opener);
  });
});
