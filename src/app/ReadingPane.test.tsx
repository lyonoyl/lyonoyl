import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Filed } from "@/features/message-list/filing/filed";
import { I18nProvider } from "@/shared/i18n";
import type { LinkAsked } from "@/shared/ipc/generated/LinkAsked";
import type { MessageDetailsDto } from "@/shared/ipc/generated/MessageDetailsDto";
import type { SentHereDto } from "@/shared/ipc/generated/SentHereDto";
import { ReadingPane } from "./ReadingPane";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return {
    ...actual,
    getMessage: vi.fn(),
    openMessageBody: vi.fn(),
    closeMessageBody: vi.fn(),
    onMessageLink: vi.fn(),
    openLink: vi.fn(),
    askAboutAWrittenLink: vi.fn(),
    onPictureMissing: vi.fn(),
    printMessage: vi.fn(),
    setMenuPrintOffered: vi.fn(),
    onPrintAsked: vi.fn(),
  };
});

const client = await import("@/shared/ipc/client");
const printing = vi.mocked(client.printMessage);
const offering = vi.mocked(client.setMenuPrintOffered);
const hearing = vi.mocked(client.onPrintAsked);
const opening = vi.mocked(client.openLink);

const DETAILS: MessageDetailsDto = {
  messageId: "42",
  subject: "Quarterly report",
  sender: "Zeta Quorin",
  senderAddress: "zeta@example.com",
  to: { shown: ["kappa@example.net"], all: 1 },
  cc: { shown: [], all: 0 },
  receivedAt: 1_700_000_000,
  unread: false,
  bodyState: "headersOnly",
  accountId: "acc-1",
  addressedToMore: false,
  named: null,
  chain: [],
  placements: [{ folderId: "1", folderName: "INBOX", folderRole: "inbox" }],
  flaggedIn: [],
  archive: null,
  junk: [],
};

/** Print chosen in the menu bar, as the core tells the window. */
let chosen: () => void = () => {};
/** Whether the listener for it is still in place. */
let listening = false;
/** Everything that hears of a link followed in a message, which is every reader on the screen. */
const hearers = new Set<(link: LinkAsked) => void>();

/** A link followed in the message, as the core tells everything that listens. */
function follow(link: LinkAsked) {
  act(() => {
    for (const hear of [...hearers]) hear(link);
  });
}

const LINK: LinkAsked = {
  name: "held-1",
  host: "example.com",
  hostAsWritten: null,
  url: "https://example.com/agenda",
  tagsRemoved: 0,
  says: null,
  alwaysAsked: false,
  mailto: false,
};

afterEach(() => {
  vi.useRealTimers();
});

beforeEach(() => {
  opening.mockReset();
  opening.mockResolvedValue(undefined);
  hearers.clear();
  vi.mocked(client.getMessage).mockResolvedValue(DETAILS);
  vi.mocked(client.openMessageBody).mockResolvedValue({
    name: "deadbeef",
    url: "lyomsg://localhost/deadbeef",
    kind: "html",
    remoteBlocked: 0,
    remoteInvisible: 0,
    remoteNotShown: 0,
    remoteNotHad: 0,
    truncated: false,
    attachments: [],
  });
  vi.mocked(client.closeMessageBody).mockResolvedValue(undefined);
  vi.mocked(client.onMessageLink).mockImplementation(async (hear) => {
    hearers.add(hear);
    return () => hearers.delete(hear);
  });
  vi.mocked(client.onPictureMissing).mockResolvedValue(() => {});
  printing.mockReset();
  printing.mockResolvedValue(undefined);
  offering.mockReset();
  offering.mockResolvedValue(undefined);
  hearing.mockReset();
  listening = false;
  hearing.mockImplementation(async (handle) => {
    chosen = handle;
    listening = true;
    return () => {
      listening = false;
    };
  });
});

function pane({
  covered = false,
  opened = { messageId: "42", folderId: "1" } as {
    messageId: string;
    folderId: string | null;
  } | null,
  sentHere = null as SentHereDto | null,
  filed = null as Filed | null,
  askBeforeLinks = true,
} = {}) {
  return (
    <I18nProvider initial="en">
      <ReadingPane
        sentHere={sentHere}
        sentFrom="acc-1"
        opened={opened}
        filed={filed}
        asked={null}
        onReply={vi.fn()}
        onForward={vi.fn()}
        onWrite={vi.fn()}
        onFlag={vi.fn()}
        onFiled={vi.fn()}
        nothingToChoose={false}
        showPictures="whenAsked"
        askBeforeLinks={askBeforeLinks}
        changed={null}
        onChangesSeen={vi.fn()}
        choice={null}
        covered={covered}
      />
    </I18nProvider>
  );
}

/** The key pressed over the window, and whether the window kept it from the web view. */
function press(
  key: string,
  { meta = false, ctrl = false, repeat = false } = {},
): boolean {
  const event = new KeyboardEvent("keydown", {
    key,
    code: `Key${key.toUpperCase()}`,
    metaKey: meta,
    ctrlKey: ctrl,
    repeat,
    bubbles: true,
    cancelable: true,
  });
  act(() => {
    window.dispatchEvent(event);
  });
  return event.defaultPrevented;
}

async function drawn() {
  await screen.findByText("Quarterly report");
  await waitFor(() => expect(offering).toHaveBeenLastCalledWith(true));
}

describe("ReadingPane, printing", () => {
  it("prints the message being read with the key every application prints with", async () => {
    render(pane());
    await drawn();

    expect(press("p", { meta: true })).toBe(true);
    await waitFor(() => expect(printing).toHaveBeenCalledTimes(1));
    expect(printing.mock.calls[0][0]).toBe("deadbeef");

    press("p", { ctrl: true });
    await waitFor(() => expect(printing).toHaveBeenCalledTimes(2));
  });

  it("asks once for a key held down", async () => {
    render(pane());
    await drawn();

    press("p", { meta: true });
    press("p", { meta: true, repeat: true });
    press("p", { meta: true, repeat: true });

    await waitFor(() => expect(printing).toHaveBeenCalledTimes(1));
  });

  it("offers Print in the menu bar once the body is drawn, and prints when it is chosen", async () => {
    render(pane());
    await drawn();
    await waitFor(() => expect(listening).toBe(true));

    act(() => chosen());

    await waitFor(() => expect(printing).toHaveBeenCalledTimes(1));
    expect(printing.mock.calls[0][0]).toBe("deadbeef");
  });

  it("prints nothing under a panel, by the key or from the menu bar, which is greyed", async () => {
    const { rerender } = render(pane());
    await drawn();

    rerender(pane({ covered: true }));

    await waitFor(() => expect(offering).toHaveBeenLastCalledWith(false));
    expect(listening).toBe(false);
    press("p", { meta: true });
    expect(printing).not.toHaveBeenCalled();
  });

  it("prints nothing while nothing is read", async () => {
    render(pane({ opened: null }));
    await screen.findByText("Select a message to read it");

    press("p", { meta: true });

    expect(printing).not.toHaveBeenCalled();
    expect(offering).not.toHaveBeenCalledWith(true);
  });

  it("greys Print in the menu bar once the pane has gone", async () => {
    const { unmount } = render(pane());
    await drawn();

    unmount();

    expect(offering).toHaveBeenLastCalledWith(false);
    expect(listening).toBe(false);
  });
});

describe("ReadingPane, a link followed in the message", () => {
  const question = () => screen.queryByRole("dialog", { name: "Open this link?" });

  it("is asked about, unless the question is turned off", async () => {
    const { rerender } = render(pane());
    await drawn();

    follow(LINK);
    expect(question()).not.toBeNull();
    expect(opening).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

    rerender(pane({ askBeforeLinks: false }));
    follow(LINK);
    await waitFor(() => expect(opening).toHaveBeenCalledWith("held-1"));
    expect(question()).toBeNull();
  });

  it("opens once while another message is on its way out over it", async () => {
    // Both hear of it: the one leaving is still on the screen, and is still listening.
    const off = { askBeforeLinks: false };
    const { container, rerender } = render(pane(off));
    await drawn();
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const filed: Filed = {
      messageId: "42",
      folderId: "1",
      what: "archived",
    } as Filed;
    rerender(pane({ ...off, filed }));
    rerender(
      pane({ ...off, filed, opened: { messageId: "43", folderId: "1" } }),
    );
    for (let turn = 0; turn < 10; turn += 1) await act(async () => {});
    expect(container.querySelector("[data-leaving]")).not.toBeNull();
    expect(hearers.size).toBe(2);

    follow(LINK);

    expect(opening).toHaveBeenCalledTimes(1);
  });

  it("opens at once in a message sent from here too, with the question turned off", async () => {
    vi.mocked(client.askAboutAWrittenLink).mockResolvedValue(LINK);
    render(
      pane({
        askBeforeLinks: false,
        opened: null,
        sentHere: {
          id: 4,
          sentAs: "<4@example.com>",
          sender: "zeta@example.com",
          senderName: null,
          to: ["kappa@example.net"],
          cc: [],
          bcc: [],
          subject: "About Tuesday",
          body: "See https://example.com/agenda now",
          preview: "See https://example.com/agenda now",
          files: [],
          writtenAt: 1_700_000_000,
          onItsWay: true,
        },
      }),
    );

    fireEvent.click(
      screen.getByRole("button", { name: "https://example.com/agenda" }),
    );

    await waitFor(() => expect(opening).toHaveBeenCalledWith("held-1"));
    expect(question()).toBeNull();
  });
});
