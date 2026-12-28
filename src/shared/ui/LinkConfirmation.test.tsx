import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { I18nProvider } from "@/shared/i18n";
import type { LinkAsked } from "@/shared/ipc/generated/LinkAsked";

import { COPIED_MS } from "./CopyLink";
import { LinkConfirmation } from "./LinkConfirmation";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return { ...actual, openLink: vi.fn() };
});

const client = await import("@/shared/ipc/client");
const opening = vi.mocked(client.openLink);

/** A link whose address runs far past the box it is shown in. */
const LINK: LinkAsked = {
  name: "held-1",
  url: `https://example.com/a/${"long/".repeat(40)}path?query=1#part`,
  host: "example.com",
  hostAsWritten: null,
  tagsRemoved: 0,
  says: null,
  alwaysAsked: false,
  mailto: false,
};

/** The clipboard of the engine the window runs in, answering as `written` says. */
function clipboardThat(written: () => Promise<void>) {
  const writeText = vi.fn(written);
  Object.defineProperty(navigator, "clipboard", {
    configurable: true,
    value: { writeText },
  });
  return writeText;
}

function ask(over: Partial<LinkAsked> = {}, canBeTurnedOff = true) {
  const onCancel = vi.fn();
  render(
    <I18nProvider initial="en">
      <LinkConfirmation
        asked={{ link: { ...LINK, ...over }, failed: false, canBeTurnedOff }}
        onCancel={onCancel}
        onFailed={() => {}}
      />
    </I18nProvider>,
  );
  return { onCancel };
}

/** What the status a screen reader hears says now. */
function heard(): string {
  return screen.getByRole("status").textContent ?? "";
}

beforeEach(() => {
  opening.mockReset();
  opening.mockResolvedValue(undefined);
});

afterEach(() => {
  vi.useRealTimers();
});

describe("the panel asking before a link opens, copying its address", () => {
  it("puts the whole address on the clipboard, as the box shows it", async () => {
    const writing = clipboardThat(() => Promise.resolve());
    ask();

    fireEvent.click(screen.getByRole("button", { name: "Copy link" }));

    await waitFor(() => expect(heard()).toBe("Link copied"));
    expect(writing).toHaveBeenCalledTimes(1);
    expect(writing).toHaveBeenCalledWith(LINK.url);
    expect(screen.getByText(LINK.url)).toBeTruthy();
  });

  it("says the link is copied in its hint and with a tick, and offers to copy again after a moment", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    clipboardThat(() => Promise.resolve());
    ask();
    const button = screen.getByRole("button", { name: "Copy link" });

    fireEvent.click(button);

    expect((await screen.findByRole("tooltip")).textContent).toContain(
      "Link copied",
    );
    expect(button.querySelector(".lucide-check")).not.toBeNull();
    expect(button.querySelector(".lucide-copy")).toBeNull();

    act(() => vi.advanceTimersByTime(COPIED_MS));

    expect(heard()).toBe("");
    expect(screen.queryByRole("tooltip")).toBeNull();
    expect(button.querySelector(".lucide-copy")).not.toBeNull();
    // Its name is what pressing it does, before and after.
    expect(button.getAttribute("aria-label")).toBe("Copy link");
  });

  it("says so when the clipboard refuses, and never that the link is copied", async () => {
    clipboardThat(() => Promise.reject(new Error("refused")));
    ask();

    fireEvent.click(screen.getByRole("button", { name: "Copy link" }));

    expect((await screen.findByRole("alert")).textContent).toBe(
      "The link could not be copied",
    );
    expect(heard()).toBe("");
    expect(screen.queryByText("Link copied")).toBeNull();
  });

  it("says so where the web view has no clipboard to write", async () => {
    Object.defineProperty(navigator, "clipboard", {
      configurable: true,
      value: undefined,
    });
    ask();

    fireEvent.click(screen.getByRole("button", { name: "Copy link" }));

    expect((await screen.findByRole("alert")).textContent).toBe(
      "The link could not be copied",
    );
  });

  it("stops saying it could not be copied once a press copies it", async () => {
    let refuse = true;
    clipboardThat(() =>
      refuse ? Promise.reject(new Error("refused")) : Promise.resolve(),
    );
    ask();
    const button = screen.getByRole("button", { name: "Copy link" });
    fireEvent.click(button);
    await screen.findByRole("alert");

    refuse = false;
    fireEvent.click(button);

    await waitFor(() => expect(heard()).toBe("Link copied"));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("neither opens the link nor answers the question", async () => {
    clipboardThat(() => Promise.resolve());
    const { onCancel } = ask();

    fireEvent.click(screen.getByRole("button", { name: "Copy link" }));
    await waitFor(() => expect(heard()).toBe("Link copied"));

    expect(opening).not.toHaveBeenCalled();
    expect(onCancel).not.toHaveBeenCalled();
    expect(screen.getByRole("dialog", { name: "Open this link?" })).toBeTruthy();

    fireEvent.keyDown(screen.getByRole("button", { name: "Copy link" }), {
      key: "Escape",
    });
    expect(onCancel).toHaveBeenCalledTimes(1);
  });

  it("leaves the focus on the refusal, so a stray Enter still declines", () => {
    clipboardThat(() => Promise.resolve());
    ask();

    expect(document.activeElement).toBe(
      screen.getByRole("button", { name: "Cancel" }),
    );
  });
});

describe("the panel asking before a link opens, showing where it leads", () => {
  it("breaks a long name anywhere, so its end is seen, and scrolls once it is taller than the window", () => {
    const host = `${"a".repeat(63)}.${"b".repeat(63)}.example.com`;
    ask({ host, says: host.replace(".com", ".net"), alwaysAsked: true }, false);

    const panel = screen.getByRole("dialog", { name: "Open this link?" });
    expect(panel.className).toContain("[overflow-wrap:anywhere]");
    expect(panel.className).toContain("max-h-full");
    expect(panel.className).toContain("overflow-y-auto");
    // Nothing in it takes the breaking back, or keeps a line whole.
    for (const line of panel.querySelectorAll("p, h1")) {
      expect(line.className).not.toMatch(/nowrap|truncate|overflow-wrap|break-(?:normal|keep)/);
    }
  });

  it("opens at its top, with the focus on the answer below", () => {
    const focus = vi.spyOn(HTMLElement.prototype, "focus");
    ask();

    expect(document.activeElement).toBe(
      screen.getByRole("button", { name: "Cancel" }),
    );
    expect(focus).toHaveBeenCalledTimes(1);
    expect(focus).toHaveBeenCalledWith({ preventScroll: true });
    focus.mockRestore();
  });
});

describe("the panel asking before a link opens, telling of the tags taken out of it", () => {
  it.each([
    [1, "Lyonoyl Mail removed one tracking tag from this link"],
    [3, "Lyonoyl Mail removed 3 tracking tags from this link"],
  ])("says how many of them there were: %i", (tagsRemoved, said) => {
    ask({ tagsRemoved });

    expect(screen.getByText(said)).toBeTruthy();
  });

  it("says nothing of tags where there were none", () => {
    ask({ tagsRemoved: 0 });

    expect(screen.queryByText(/tracking tag/)).toBeNull();
  });
});

describe("the panel asking before a link opens, telling of one that pretends", () => {
  it("names the site its words say and the one it leads to", () => {
    ask({ says: "example.net", alwaysAsked: true }, false);

    expect(
      screen.getByText("This link says example.net, but it leads to example.com"),
    ).toBeTruthy();
  });

  it("names where it leads as the link writes it, which a look-alike cannot hide in", () => {
    ask(
      {
        says: "example.com",
        host: "ex\u0430mple.com",
        hostAsWritten: "xn--exmple-4nf.com",
        alwaysAsked: true,
      },
      false,
    );

    expect(
      screen.getByText(
        "This link says example.com, but it leads to xn--exmple-4nf.com",
      ),
    ).toBeTruthy();
  });

  it("says nothing of that where its words name no other site", () => {
    ask();

    expect(screen.queryByText(/This link says/)).toBeNull();
  });
});

describe("the panel asking before a link opens, telling that it can be turned off", () => {
  const LINE = "You can turn this question off in the settings";

  it("says so of a question asked about every link", () => {
    ask();

    expect(screen.getByText(LINE)).toBeTruthy();
  });

  it("says nothing of it where the question is asked whatever the settings say", () => {
    ask({ says: "example.net", alwaysAsked: true }, false);

    expect(screen.queryByText(LINE)).toBeNull();
  });
});
