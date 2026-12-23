import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { createTranslator, I18nProvider } from "@/shared/i18n";
import { AddMenu } from "./AddMenu";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return { ...actual, createAccountGroup: vi.fn() };
});

const client = await import("@/shared/ipc/client");
const makeGroup = vi.mocked(client.createAccountGroup);

const PLUS = { name: "Add an account or a group" };

type Drawn = { folded?: boolean; hidden?: boolean };

function renderPlus(drawn: Drawn = {}, language = "en") {
  const onAddAccount = vi.fn();
  const onGroupAdded = vi.fn();
  const plus = (as: Drawn) => (
    <I18nProvider initial={language}>
      <AddMenu
        onAddAccount={onAddAccount}
        onGroupAdded={onGroupAdded}
        {...as}
      />
    </I18nProvider>
  );
  const { rerender, unmount } = render(plus(drawn));
  return {
    onAddAccount,
    onGroupAdded,
    unmount,
    redraw: (as: Drawn) => rerender(plus(as)),
  };
}

/** Opens the plus's menu the way a pointer does. */
function openMenu(name: string = PLUS.name) {
  fireEvent.pointerDown(screen.getByRole("button", { name }), {
    button: 0,
    ctrlKey: false,
  });
}

/** The side of the plus its menu was placed on. */
function menuSide(): string | null | undefined {
  return document
    .querySelector("[data-slot=dropdown-menu-content]")
    ?.getAttribute("data-side");
}

/**
 * The plus laid out in the middle of a screen with room round it, and everything else as large as
 * that screen. The test's page lays out nothing: its screen is no width at all, and every box is a
 * box nothing fits in — the page itself among them, once an open menu stops it scrolling — so a
 * menu is placed wherever the overflow happens to be least rather than on the side it asked for.
 */
function layOutInTheMiddle() {
  const html = document.documentElement;
  vi.spyOn(html, "clientWidth", "get").mockReturnValue(1280);
  vi.spyOn(html, "clientHeight", "get").mockReturnValue(800);
  if (window.visualViewport) {
    vi.spyOn(window.visualViewport, "width", "get").mockReturnValue(1280);
    vi.spyOn(window.visualViewport, "height", "get").mockReturnValue(800);
  }
  const box = (left: number, top: number, width: number, height: number) => ({
    x: left,
    y: top,
    left,
    top,
    width,
    height,
    right: left + width,
    bottom: top + height,
    toJSON: () => ({}),
  });
  vi.spyOn(HTMLElement.prototype, "getBoundingClientRect").mockImplementation(
    function (this: HTMLElement) {
      return this.tagName === "BUTTON"
        ? box(626, 386, 28, 28)
        : box(0, 0, 1280, 800);
    },
  );
}

/** Chooses Add group, and hands back the field the panel puts the typing in. */
async function startAGroup() {
  openMenu();
  fireEvent.click(await screen.findByRole("menuitem", { name: "Add group" }));
  return screen.findByRole("textbox", { name: "Group name" });
}

/** Long enough for the menu's own wait before it hands the focus back. */
async function aMoment() {
  await act(() => new Promise((resolve) => setTimeout(resolve, 20)));
}

beforeEach(() => {
  makeGroup.mockReset();
  makeGroup.mockResolvedValue("g1");
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("the plus at the sidebar's foot", () => {
  it("opens its menu above it, at the foot of the window where there is no room below", async () => {
    layOutInTheMiddle();
    renderPlus();

    openMenu();
    await screen.findAllByRole("menuitem");

    expect(menuSide()).toBe("top");
  });

  it("opens its menu beside the folded rail rather than over its icons, towards the mail", async () => {
    layOutInTheMiddle();
    const arabic = createTranslator("ar");
    for (const [language, name, side] of [
      ["en", PLUS.name, "right"],
      ["ar", arabic("shell.add"), "left"],
    ] as const) {
      const { unmount } = renderPlus({ folded: true }, language);

      openMenu(name);
      await screen.findAllByRole("menuitem");

      expect(menuSide(), language).toBe(side);
      unmount();
    }
  });

  it("is out of sight and out of reach while hidden, and the same button once it is back", () => {
    const { redraw } = renderPlus({ hidden: true });

    expect(screen.queryByRole("button", PLUS)).toBeNull();
    // Kept rather than taken out, so the focus can come back to it.
    const kept = screen.getByLabelText(PLUS.name, { selector: "button" });
    expect((kept as HTMLButtonElement).hidden).toBe(true);

    redraw({});

    expect(screen.getByRole("button", PLUS)).toBe(kept);
  });

  it("offers a mailbox or a group, and does nothing until one is chosen", async () => {
    const { onAddAccount } = renderPlus();

    openMenu();

    const offered = await screen.findAllByRole("menuitem");
    expect(offered.map((item) => item.textContent)).toEqual([
      "Add account",
      "Add group",
    ]);
    expect(onAddAccount).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("connects a mailbox once the menu has gone", async () => {
    const { onAddAccount } = renderPlus();

    openMenu();
    fireEvent.click(
      await screen.findByRole("menuitem", { name: "Add account" }),
    );

    // Once the menu has gone, so the screen it opens keeps the focus it takes.
    await waitFor(() => expect(onAddAccount).toHaveBeenCalledTimes(1));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(makeGroup).not.toHaveBeenCalled();
  });

  it("names a group in a panel whose field holds the typing, and keeps holding it", async () => {
    renderPlus();

    const field = await startAGroup();

    expect(screen.getByRole("dialog", { name: "Add group" })).toBeTruthy();
    await waitFor(() => expect(document.activeElement).toBe(field));
    // The menu hands the focus back to the plus a moment after it closes. Let through, the first
    // letter typed goes to the plus, and the panel waits with its field empty.
    await aMoment();
    expect(document.activeElement).toBe(field);
  });

  it("makes the group as typed, closes the panel, tells the sidebar, and is back on the plus", async () => {
    const { onGroupAdded } = renderPlus();
    const field = await startAGroup();

    fireEvent.change(field, { target: { value: "Work" } });
    fireEvent.submit(field.closest("form")!);

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(onGroupAdded).toHaveBeenCalledTimes(1);
    expect(makeGroup).toHaveBeenCalledWith("Work");
    expect(document.activeElement).toBe(screen.getByRole("button", PLUS));
  });

  it("tells the sidebar nothing when the core refuses the group", async () => {
    makeGroup.mockRejectedValue({
      code: "storageUnavailable",
      message: "",
      path: null,
    });
    const { onGroupAdded } = renderPlus();
    const field = await startAGroup();

    fireEvent.change(field, { target: { value: "Work" } });
    fireEvent.submit(field.closest("form")!);

    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(onGroupAdded).not.toHaveBeenCalled();
  });

  it("is back on the plus when the panel is left with Escape", async () => {
    renderPlus();
    const field = await startAGroup();

    fireEvent.keyDown(field, { key: "Escape", bubbles: true });

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(makeGroup).not.toHaveBeenCalled();
    expect(document.activeElement).toBe(screen.getByRole("button", PLUS));
  });
});
