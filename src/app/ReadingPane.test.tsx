import { act, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { I18nProvider } from "@/shared/i18n";
import type { MessageDetailsDto } from "@/shared/ipc/generated/MessageDetailsDto";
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
  archive: null,
};

/** Print chosen in the menu bar, as the core tells the window. */
let chosen: () => void = () => {};
/** Whether the listener for it is still in place. */
let listening = false;

beforeEach(() => {
  vi.mocked(client.getMessage).mockResolvedValue(DETAILS);
  vi.mocked(client.openMessageBody).mockResolvedValue({
    name: "deadbeef",
    url: "lyomsg://localhost/deadbeef",
    kind: "html",
    remoteBlocked: 0,
    remoteNotShown: 0,
    remoteNotHad: 0,
    truncated: false,
    attachments: [],
  });
  vi.mocked(client.closeMessageBody).mockResolvedValue(undefined);
  vi.mocked(client.onMessageLink).mockResolvedValue(() => {});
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
} = {}) {
  return (
    <I18nProvider initial="en">
      <ReadingPane
        sentHere={null}
        sentFrom={null}
        opened={opened}
        filed={null}
        answerAsked={0}
        answerAllAsked={0}
        onReply={vi.fn()}
        forwardAsked={0}
        throwAwayAsked={0}
        onForward={vi.fn()}
        onWrite={vi.fn()}
        onFiled={vi.fn()}
        nothingToChoose={false}
        showPictures="whenAsked"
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
