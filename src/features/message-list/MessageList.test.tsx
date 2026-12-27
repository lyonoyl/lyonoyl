import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import {
  afterAll,
  afterEach,
  beforeAll,
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from "vitest";

import { useState } from "react";

import { applyNativeFeel } from "@/app/native-feel";
import { I18nProvider } from "@/shared/i18n";
import type { ChosenDto } from "@/shared/ipc/generated/ChosenDto";
import type { ListRowDto } from "@/shared/ipc/generated/ListRowDto";
import type { MessageAskedDto } from "@/shared/ipc/generated/MessageAskedDto";
import type { NextUnreadDto } from "@/shared/ipc/generated/NextUnreadDto";
import type { ViewScopeDto } from "@/shared/ipc/generated/ViewScopeDto";
import type { ViewWindowDto } from "@/shared/ipc/generated/ViewWindowDto";
import { systemHere } from "@/shared/platform";
import {
  CARRYING_MAIL,
  carriedMail,
  putMailDown,
} from "@/shared/ui/carriedMail";
import type { Asked } from "@/shared/ui/keys";
import type { Choice } from "./choosing/chosen";
import { MessageList } from "./MessageList";
import type { FlagAsked } from "./MessageListProps";
import { LEAVING_MS, LIST_GUTTER, ROW_HEIGHT } from "./rows/rows";
import { PAGE_SIZE } from "./useMessageWindows";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return {
    ...actual,
    getViewWindow: vi.fn(),
    getConversation: vi.fn(),
    flagMessages: vi.fn(),
    unflagConversations: vi.fn(),
    junkMessages: vi.fn(),
    markMessageRead: vi.fn(),
    tryActionAgain: vi.fn(),
    deleteMessage: vi.fn(),
    archiveMessage: vi.fn(),
    deleteMessages: vi.fn(),
    archiveMessages: vi.fn(),
    markMessagesRead: vi.fn(),
    moveMessage: vi.fn(),
    moveMessages: vi.fn(),
    getMailboxTree: vi.fn(),
    getViewMembers: vi.fn(),
    getNextUnread: vi.fn(),
    setMenuMessageOffered: vi.fn(),
    onMessageAsked: vi.fn(),
  };
});

const {
  getViewWindow,
  getConversation,
  flagMessages,
  unflagConversations,
  junkMessages,
  markMessageRead,
  tryActionAgain,
  archiveMessage,
  deleteMessage,
  deleteMessages,
  archiveMessages,
  markMessagesRead,
  moveMessage,
  moveMessages,
  getMailboxTree,
  getViewMembers,
  getNextUnread,
  setMenuMessageOffered,
  onMessageAsked,
} = await import("@/shared/ipc/client");
const windowFor = vi.mocked(getViewWindow);
const conversationFor = vi.mocked(getConversation);
const flagging = vi.mocked(flagMessages);
const unflagging = vi.mocked(unflagConversations);
const junking = vi.mocked(junkMessages);
const marking = vi.mocked(markMessageRead);
const asking = vi.mocked(tryActionAgain);
const deleting = vi.mocked(deleteMessage);
const archiving = vi.mocked(archiveMessage);
const deletingMany = vi.mocked(deleteMessages);
const archivingMany = vi.mocked(archiveMessages);
const markingMany = vi.mocked(markMessagesRead);
const moving = vi.mocked(moveMessage);
const movingMany = vi.mocked(moveMessages);
const tree = vi.mocked(getMailboxTree);
const members = vi.mocked(getViewMembers);
const unreadFor = vi.mocked(getNextUnread);
const menuOffers = vi.mocked(setMenuMessageOffered);
const menuAsks = vi.mocked(onMessageAsked);
/** What the menu bar's Message menu says was chosen, once the list listens for it. */
let chooseInTheMenu: (asked: MessageAskedDto) => void = () => {};

/** The virtualizer measures the viewport, and a test environment reports zero for everything. */
const VIEWPORT_HEIGHT = 600;

beforeAll(() => {
  // The virtualizer asks a ResizeObserver for the viewport size. The one this environment ships
  // reports zero, which would render an empty list; reporting nothing makes the virtualizer fall
  // back to getBoundingClientRect, stubbed below.
  class MeasuringObserver {
    constructor(private readonly callback: ResizeObserverCallback) {}
    observe() {
      this.callback([], this as unknown as ResizeObserver);
    }
    unobserve() {}
    disconnect() {}
  }
  globalThis.ResizeObserver =
    MeasuringObserver as unknown as typeof ResizeObserver;

  // The virtualizer measures the viewport through offsetHeight, which this environment leaves at
  // zero for every element.
  for (const [property, value] of [
    ["clientHeight", VIEWPORT_HEIGHT],
    ["offsetHeight", VIEWPORT_HEIGHT],
    ["clientWidth", 900],
    ["offsetWidth", 900],
  ] as const) {
    Object.defineProperty(HTMLElement.prototype, property, {
      configurable: true,
      get() {
        return value;
      },
    });
  }
  HTMLElement.prototype.getBoundingClientRect =
    function getBoundingClientRect() {
      return {
        width: 900,
        height: VIEWPORT_HEIGHT,
        top: 0,
        left: 0,
        right: 900,
        bottom: VIEWPORT_HEIGHT,
        x: 0,
        y: 0,
        toJSON: () => ({}),
      } as DOMRect;
    };
  HTMLElement.prototype.scrollTo = () => {};
});

function page(offset: number, total: number, count = PAGE_SIZE): ViewWindowDto {
  return {
    rows: Array.from(
      { length: Math.min(count, Math.max(0, total - offset)) },
      (_, position) => {
        const index = offset + position;
        return {
          inConversation: 1,
          conversationId: null,
          messageId: `${index + 1}`,
          folderId: "1",
          stopped: null,
          subject: `Subject ${index}`,
          sender: `sender${index}@example.com`,
          preview: null,
          receivedAt: 1_700_000_000 - index * 60,
          unread: index % 5 === 0,
          flagged: false,
          othersFlagged: false,
          leaving: false,
          arriving: false,
        };
      },
    ),
    total,
    viewEpoch: "1",
    notAnswering: [],
  };
}

function renderList(emptyState?: React.ReactNode, language = "en") {
  return render(
    <I18nProvider initial={language}>
      <MessageList
        scope={{ kind: "folder", folderId: "1" }}
        emptyState={emptyState}
      />
    </I18nProvider>,
  );
}

/**
 * The list, once it has stopped asking for windows.
 *
 * `findByText("Subject 0")` proves the first window arrived, and that is not the same as the list
 * having settled: the virtualizer reports what is visible, the list asks for that range, and those
 * answers land afterwards. A test that acted on the first row and then read the rendered rows was
 * racing one of those arrivals — which re-renders, shifts what the virtualizer returns, and moves
 * the row the assertion was about. It showed as one test in twenty failing, a different one each
 * time, in whichever test the arrival happened to land.
 */
async function settled() {
  await screen.findByText("Subject 0");

  let asked = windowFor.mock.calls.length;
  await waitFor(() => {
    const now = windowFor.mock.calls.length;
    const quiet = now === asked;
    asked = now;
    expect(quiet, "the list is still asking for windows").toBe(true);
  });
}

/**
 * Chooses the first row, the way a first arrow press does in a list where nothing is chosen yet.
 *
 * Every list starts with nothing chosen, so a test about moving from a row has to choose one.
 */
async function chooseTheFirstRow() {
  const list = screen.getByRole("listbox");
  fireEvent.keyDown(list, { key: "ArrowDown" });
  await waitFor(() =>
    expect(list.getAttribute("aria-activedescendant")).toBe(
      "message-list-row-0",
    ),
  );
  return list;
}

beforeEach(() => {
  vi.useRealTimers();
  windowFor.mockReset();
  // Reset rather than cleared: a test that leaves an answer behind makes the next one pass for a
  // reason that is not its own.
  //
  // Answering again straight away, though, because a reset mock returns `undefined` and the list
  // calls `.catch` on what it gets back. Whether it makes the call at all depends on what the
  // person did in that test — opening an unread row is what marks it read — so a test that never
  // meant to exercise this would fail on a timing it did not choose, in a different test each
  // run. A default answer here is the difference between a suite that is red about a real thing
  // and one that is red about the order its own effects happened to fire in.
  marking.mockReset();
  marking.mockResolvedValue(1);
  flagging.mockReset();
  flagging.mockResolvedValue(undefined);
  unflagging.mockReset();
  unflagging.mockImplementation(async (chosen: ChosenDto[]) => chosen);
  junking.mockReset();
  junking.mockImplementation(async (chosen: ChosenDto[]) => chosen);
  asking.mockReset();
  asking.mockResolvedValue(undefined);
  deleting.mockReset();
  deleting.mockResolvedValue(true);
  archiving.mockReset();
  archiving.mockResolvedValue(true);
  // A press answers with what it filed, which by default is every message it was given.
  deletingMany.mockReset();
  deletingMany.mockImplementation(async (chosen: ChosenDto[]) => chosen);
  archivingMany.mockReset();
  archivingMany.mockImplementation(async (chosen: ChosenDto[]) => chosen);
  markingMany.mockReset();
  markingMany.mockResolvedValue(1);
  moving.mockReset();
  moving.mockResolvedValue(true);
  movingMany.mockReset();
  movingMany.mockImplementation(async (chosen: ChosenDto[]) => chosen);
  // The members of the view are the rows of the windows the test answers with, every one of them,
  // read from the answers themselves rather than asked for: the core names them without the
  // window reading a row.
  members.mockReset();
  members.mockImplementation(async () => {
    const answer = windowFor.getMockImplementation();
    if (answer === undefined) return [];
    const asked = (offset: number) =>
      answer({
        scope: { kind: "folder", folderId: "1" },
        unreadOnly: false,
        keeping: null,
        offset,
        limit: PAGE_SIZE,
      });
    const first = await asked(0);
    const rows = [...first.rows];
    for (let offset = PAGE_SIZE; offset < first.total; offset += PAGE_SIZE) {
      rows.push(...(await asked(offset)).rows);
    }
    return rows.flatMap((row) =>
      row.folderId === null
        ? []
        : [
            {
              messageId: row.messageId,
              folderId: row.folderId,
              unread: row.unread,
              flagged: row.flagged || row.othersFlagged,
            },
          ],
    );
  });
  tree.mockReset();
  tree.mockResolvedValue({
    askedThrough: 0,
    accounts: [
      {
        accountId: "acc-1",
        email: "zeta@example.com",
        displayName: "Zeta Quorin",
        collapsed: false,
        place: 0,
        signsIn: "password" as const,
        answered: true,
        archive: "3",
        unread: 0,
        folders: [
          {
            folderId: "1",
            name: "INBOX",
            role: "inbox",
            total: 9,
            unread: 0,
            draftsHere: 0,
            canReceive: true,
            canBeChanged: false,
          },
          {
            folderId: "3",
            name: "Archive",
            role: "archive",
            total: 0,
            unread: 0,
            draftsHere: 0,
            canReceive: true,
            canBeChanged: false,
          },
          {
            folderId: "4",
            name: "Projects",
            role: "custom",
            total: 0,
            unread: 0,
            draftsHere: 0,
            canReceive: true,
            canBeChanged: true,
          },
        ],
      },
    ],
  } as never);
  unreadFor.mockReset();
  unreadFor.mockResolvedValue(null);
  menuOffers.mockReset();
  menuOffers.mockResolvedValue(undefined);
  menuAsks.mockReset();
  menuAsks.mockImplementation(async (handle) => {
    chooseInTheMenu = handle;
    return () => {};
  });
  // Answering with nothing rather than being cleared, for the same reason: a conversation that is
  // asked for and never answered leaves a row saying it is open with nothing under it.
  conversationFor.mockReset();
  conversationFor.mockResolvedValue([]);
});

describe("MessageList", () => {
  /** A page whose first row carries an instruction that stopped. */
  function pageWithAStop(reason: string) {
    return async (request: { offset: number }) => {
      const window = page(request.offset, 3);
      const rows = [...window.rows];
      if (rows[0]) rows[0] = { ...rows[0], stopped: reason };
      return { ...window, rows };
    };
  }

  /** A page whose rows carry the names given, in that order. */
  function pageOf(names: string[]): ViewWindowDto {
    const built = page(0, names.length);
    return {
      ...built,
      rows: built.rows.map((row, at) => ({
        ...row,
        messageId: names[at] ?? row.messageId,
        subject: `Subject ${at}`,
        unread: true,
      })),
    };
  }

  it("draws no frame round the list, however the focus arrived and wherever the keys moved", async () => {
    // The selected row says where a person is. The list takes the focus by itself once a message
    // is filed away, and a frame round the whole column then lit up at the press of a button that
    // had nothing to do with it.
    windowFor.mockImplementation((request) =>
      Promise.resolve(page(request.offset, 3)),
    );
    renderList();
    await settled();
    const list = screen.getByRole("listbox");
    const framed = () =>
      list.className
        .split(/\s+/)
        .some((name) => /(^|:)(ring|outline)(-|$)/.test(name) && name !== "outline-none");

    act(() => list.focus());
    expect(framed(), "a frame where the focus arrived").toBe(false);
    expect(list.className.split(/\s+/)).toContain("outline-none");

    fireEvent.keyDown(list, { key: "ArrowDown" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-0",
      ),
    );
    expect(framed(), "a frame while the keys move").toBe(false);
  });

  it("marks nothing read when an arrow moved nothing and the rows then changed", async () => {
    // The flag saying somebody moved is armed by the keystroke and spent by the effect that
    // follows it. An arrow at the top of the list moves nothing, React bails out of a state set
    // to what it already holds, and that effect never runs — so the flag stayed armed until the
    // next thing that moved the rows, and a message nobody chose was read on the server.
    let arrived = false;
    windowFor.mockImplementation(() =>
      Promise.resolve(
        pageOf(arrived ? ["new", "a", "b", "c"] : ["a", "b", "c"]),
      ),
    );

    const { rerender } = render(
      <I18nProvider initial="en">
        <MessageList scope={{ kind: "folder", folderId: "1" }} generation={0} />
      </I18nProvider>,
    );
    await settled();

    await chooseTheFirstRow();
    fireEvent.keyDown(screen.getByRole("listbox"), { key: "ArrowUp" });
    marking.mockClear();

    arrived = true;
    rerender(
      <I18nProvider initial="en">
        <MessageList scope={{ kind: "folder", folderId: "1" }} generation={1} />
      </I18nProvider>,
    );
    // The message that was selected is now one row down, and the selection followed it by name
    // rather than staying on the position — which is the list working as designed, and the proof
    // that nothing read this as somebody opening the newcomer.
    await screen.findByText("Subject 3");
    await waitFor(() =>
      expect(
        screen.getByRole("listbox").getAttribute("aria-activedescendant"),
      ).toBe("message-list-row-1"),
    );

    expect(marking).not.toHaveBeenCalled();
  });

  it("marks nothing read when the words being looked for change", async () => {
    // The list is deliberately not remounted while somebody types — a key that moved with the
    // words would take the scroll position and the loaded rows on every letter — so nothing about
    // it is thrown away between one question and the next. A selection is a position, and a
    // position in the answer to the old question names a different message in the new one.
    windowFor.mockImplementation((request) =>
      Promise.resolve(
        pageOf(
          request.scope.kind === "looking" && request.scope.typed === "quarter"
            ? ["a", "b", "c"]
            : ["x", "y", "z"],
        ),
      ),
    );

    const { rerender } = render(
      <I18nProvider initial="en">
        <MessageList scope={{ kind: "looking", typed: "quarter" }} />
      </I18nProvider>,
    );
    await settled();

    const list = await chooseTheFirstRow();
    fireEvent.keyDown(list, { key: "ArrowDown" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-1",
      ),
    );
    marking.mockClear();

    rerender(
      <I18nProvider initial="en">
        <MessageList scope={{ kind: "looking", typed: "quarterly" }} />
      </I18nProvider>,
    );
    await screen.findByText("Subject 0");
    // The message being read is not in the new answer, so nothing in it is chosen — and nothing
    // in it was read by being landed on either.
    await waitFor(() =>
      expect(
        screen.getByRole("listbox").getAttribute("aria-activedescendant"),
      ).toBeNull(),
    );

    expect(marking).not.toHaveBeenCalled();
  });

  it("says how many messages a conversation holds, and says nothing for one", async () => {
    // A "1" beside every subject would be noise on every row and information on none.
    windowFor.mockImplementation(async (request) => {
      const page_ = page(request.offset, 2);
      page_.rows = page_.rows.map((row, at) => ({
        ...row,
        inConversation: at === 0 ? 7 : 1,
        conversationId: at === 0 ? "a" : null,
      }));
      return page_;
    });
    renderList();
    await settled();
    const said = await screen.findByLabelText(
      "7 messages in this conversation",
    );
    expect(said.textContent).toBe("7");
    expect(
      screen.queryByLabelText(/1 messages in this conversation/),
    ).toBeNull();
  });

  it("opens a conversation under its row, and closes it again", async () => {
    // The number is the way in and the way out: the messages appear under the row that stands for
    // them, and everything below moves down by exactly as much as appeared.
    windowFor.mockImplementation(async (request) => {
      const page_ = page(request.offset, 3);
      page_.rows = page_.rows.map((row, at) => ({
        ...row,
        inConversation: at === 0 ? 3 : 1,
        conversationId: at === 0 ? "a" : null,
      }));
      return page_;
    });
    conversationFor.mockResolvedValue([
      { ...page(0, 1).rows[0], messageId: "a", subject: "Oldest reply" },
      { ...page(0, 1).rows[0], messageId: "b", subject: "Middle reply" },
      { ...page(0, 1).rows[0], messageId: "1", subject: "Subject 0" },
    ]);

    renderList();
    await settled();

    const below = () =>
      screen.getByText("Subject 1").closest("[role='option']") as HTMLElement;
    const wasAt = below().style.transform;
    expect(wasAt).toBe(`translateY(${LIST_GUTTER + ROW_HEIGHT.comfortable}px)`);

    fireEvent.click(screen.getByLabelText("3 messages in this conversation"));

    expect(await screen.findByText("Oldest reply")).toBeTruthy();
    expect(screen.getByText("Middle reply")).toBeTruthy();
    // Three messages appeared above it, so it stands three rows lower — not two, not four.
    await waitFor(() =>
      expect(below().style.transform).toBe(
        `translateY(${LIST_GUTTER + ROW_HEIGHT.comfortable * 4}px)`,
      ),
    );

    fireEvent.click(screen.getByLabelText("3 messages in this conversation"));

    await waitFor(() => expect(screen.queryByText("Oldest reply")).toBeNull());
    expect(below().style.transform).toBe(wasAt);

    // Closing asks nobody anything, and opening again shows what was already read rather than
    // waiting for it a second time.
    expect(conversationFor).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByLabelText("3 messages in this conversation"));
    expect(screen.getByText("Oldest reply")).toBeTruthy();
  });

  /** A window whose first row stands for the conversation named "a". */
  function windowWhereTheFirstRowIsAConversation(
    of: number,
    shownBy: string,
    epoch = "1",
  ) {
    return async (request: { offset: number }) => {
      const page_ = page(request.offset, 3);
      page_.rows = page_.rows.map((row, at) => ({
        ...row,
        messageId: at === 0 ? shownBy : row.messageId,
        inConversation: at === 0 ? of : 1,
        conversationId: at === 0 ? "a" : null,
      }));
      return { ...page_, viewEpoch: epoch };
    };
  }

  it("redraws an open conversation a reply lands in, instead of closing it", async () => {
    // A reply arriving moves every row and makes a different message the newest, which is the row
    // the conversation is now shown by. Held by where it sat, or by the message it showed, the
    // conversation somebody was reading closed itself exactly when something happened in it.
    windowFor.mockImplementation(windowWhereTheFirstRowIsAConversation(2, "1"));
    conversationFor.mockResolvedValue([
      { ...page(0, 1).rows[0], messageId: "a", subject: "Oldest reply" },
      { ...page(0, 1).rows[0], messageId: "1", subject: "Subject 0" },
    ]);

    const view = render(
      <I18nProvider initial="en">
        <MessageList scope={{ kind: "folder", folderId: "1" }} generation={0} />
      </I18nProvider>,
    );
    await settled();
    fireEvent.click(screen.getByLabelText("2 messages in this conversation"));
    expect(await screen.findByText("Oldest reply")).toBeTruthy();

    // The reply lands. The conversation holds three now and is shown by the reply itself.
    windowFor.mockImplementation(
      windowWhereTheFirstRowIsAConversation(3, "the-reply", "2"),
    );
    conversationFor.mockResolvedValue([
      { ...page(0, 1).rows[0], messageId: "a", subject: "Oldest reply" },
      { ...page(0, 1).rows[0], messageId: "1", subject: "Subject 0" },
      {
        ...page(0, 1).rows[0],
        messageId: "the-reply",
        subject: "What just arrived",
      },
    ]);
    view.rerender(
      <I18nProvider initial="en">
        <MessageList scope={{ kind: "folder", folderId: "1" }} generation={1} />
      </I18nProvider>,
    );

    expect(await screen.findByText("What just arrived")).toBeTruthy();
    expect(screen.getByText("Oldest reply")).toBeTruthy();
  });

  it("shows nothing under a row that is not the conversation that was opened", async () => {
    // The other half of holding a conversation by its name: a row standing for something else is
    // not the place to draw it, and neither is the position it had before the list moved.
    windowFor.mockImplementation(windowWhereTheFirstRowIsAConversation(2, "1"));
    conversationFor.mockResolvedValue([
      { ...page(0, 1).rows[0], messageId: "a", subject: "Oldest reply" },
      { ...page(0, 1).rows[0], messageId: "1", subject: "Subject 0" },
    ]);

    const view = render(
      <I18nProvider initial="en">
        <MessageList scope={{ kind: "folder", folderId: "1" }} generation={0} />
      </I18nProvider>,
    );
    await settled();
    fireEvent.click(screen.getByLabelText("2 messages in this conversation"));
    expect(await screen.findByText("Oldest reply")).toBeTruthy();

    // Every row now stands for a message and none for that conversation.
    windowFor.mockImplementation(async (request) => ({
      ...page(request.offset, 3),
      viewEpoch: "2",
    }));
    view.rerender(
      <I18nProvider initial="en">
        <MessageList scope={{ kind: "folder", folderId: "1" }} generation={1} />
      </I18nProvider>,
    );

    await waitFor(() => expect(screen.queryByText("Oldest reply")).toBeNull());

    // And the list keeps no room for it either: a conversation drawing nothing while the places
    // under it stay counted pushes every row below it down past two gaps that hold no message.
    await waitFor(() =>
      expect(
        (
          screen
            .getByText("Subject 1")
            .closest("[role='option']") as HTMLElement
        ).style.transform,
      ).toBe(`translateY(${LIST_GUTTER + ROW_HEIGHT.comfortable}px)`),
    );
  });

  it("leaves the row as it was when the conversation cannot be read", async () => {
    // A row that says it is open with nothing under it is worse than one that never opened.
    windowFor.mockImplementation(async (request) => {
      const page_ = page(request.offset, 2);
      page_.rows = page_.rows.map((row, at) => ({
        ...row,
        inConversation: at === 0 ? 4 : 1,
        conversationId: at === 0 ? "a" : null,
      }));
      return page_;
    });
    conversationFor.mockRejectedValue(new Error("no"));

    renderList();
    await settled();

    const badge = screen.getByLabelText("4 messages in this conversation");
    fireEvent.click(badge);

    await waitFor(() =>
      expect(badge.getAttribute("aria-expanded")).toBe("false"),
    );
    expect(
      screen.getByText("Subject 1").closest("[role='option']"),
    ).toBeTruthy();
  });

  /** Three rows, the first of them standing for a conversation of three messages. */
  function aListWithAConversation() {
    windowFor.mockImplementation(async (request) => {
      const page_ = page(request.offset, 3);
      page_.rows = page_.rows.map((row, at) => ({
        ...row,
        inConversation: at === 0 ? 3 : 1,
        conversationId: at === 0 ? "a" : null,
      }));
      return page_;
    });
    conversationFor.mockResolvedValue([
      {
        ...page(0, 1).rows[0],
        messageId: "a",
        subject: "Oldest reply",
        unread: false,
      },
      {
        ...page(0, 1).rows[0],
        messageId: "b",
        subject: "Middle reply",
        unread: false,
      },
      {
        ...page(0, 1).rows[0],
        messageId: "1",
        subject: "Subject 0",
        unread: false,
      },
    ]);
  }

  /** Opens the conversation on the first row and waits for its messages to arrive. */
  async function openTheConversation() {
    fireEvent.click(screen.getByLabelText("3 messages in this conversation"));
    await screen.findByText("Oldest reply");
  }

  it("walks into an open conversation and out of its far end", async () => {
    // Without this the messages under a row are reachable by pointer only: the arrows step over
    // the whole conversation and land on the row below it.
    aListWithAConversation();
    renderList();
    await settled();
    await openTheConversation();

    const list = await chooseTheFirstRow();
    fireEvent.keyDown(list, { key: "ArrowDown" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-0-inside-0",
      ),
    );
    expect(
      screen
        .getByText("Oldest reply")
        .closest("[role=option]")
        ?.getAttribute("aria-selected"),
    ).toBe("true");

    fireEvent.keyDown(list, { key: "ArrowDown" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-0-inside-1",
      ),
    );

    // Three messages, then the row under the conversation — not the row three places down.
    fireEvent.keyDown(list, { key: "ArrowDown" });
    fireEvent.keyDown(list, { key: "ArrowDown" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-1",
      ),
    );
  });

  it("comes back up out of a conversation the way it went in", async () => {
    aListWithAConversation();
    renderList();
    await settled();
    await openTheConversation();

    const list = await chooseTheFirstRow();
    fireEvent.keyDown(list, { key: "ArrowDown" });
    fireEvent.keyDown(list, { key: "ArrowDown" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-0-inside-1",
      ),
    );

    fireEvent.keyDown(list, { key: "ArrowUp" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-0-inside-0",
      ),
    );

    fireEvent.keyDown(list, { key: "ArrowUp" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-0",
      ),
    );
  });

  it("lands on the last message of an open conversation when coming up onto its row", async () => {
    // Coming up onto a row whose conversation is open and stopping there would step over every
    // message in it, which is the same hole in the other direction.
    aListWithAConversation();
    renderList();
    await settled();
    await openTheConversation();

    const list = await chooseTheFirstRow();
    for (let press = 0; press < 4; press += 1)
      fireEvent.keyDown(list, { key: "ArrowDown" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-1",
      ),
    );

    fireEvent.keyDown(list, { key: "ArrowUp" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-0-inside-2",
      ),
    );
  });

  it("opens and closes a conversation without reaching for the number beside it", async () => {
    aListWithAConversation();
    renderList();
    await settled();

    const list = await chooseTheFirstRow();
    fireEvent.keyDown(list, { key: "ArrowRight" });
    expect(await screen.findByText("Oldest reply")).toBeTruthy();

    fireEvent.keyDown(list, { key: "ArrowRight" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-0-inside-0",
      ),
    );

    fireEvent.keyDown(list, { key: "ArrowLeft" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-0",
      ),
    );
    // Coming out of a conversation is not closing it: its messages are still under the row, and
    // it takes the second press to fold them away.
    expect(screen.getByText("Oldest reply")).toBeTruthy();

    fireEvent.keyDown(list, { key: "ArrowLeft" });
    await waitFor(() => expect(screen.queryByText("Oldest reply")).toBeNull());
  });

  it("opens a conversation with the left arrow in a window that runs right to left", async () => {
    // Mirrored, the conversation opens towards the left, where its messages are drawn from.
    aListWithAConversation();
    renderList(undefined, "ar");
    await settled();

    const list = await chooseTheFirstRow();
    fireEvent.keyDown(list, { key: "ArrowRight" });
    expect(screen.queryByText("Oldest reply")).toBeNull();

    fireEvent.keyDown(list, { key: "ArrowLeft" });
    expect(await screen.findByText("Oldest reply")).toBeTruthy();

    fireEvent.keyDown(list, { key: "ArrowLeft" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-0-inside-0",
      ),
    );

    fireEvent.keyDown(list, { key: "ArrowRight" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-0",
      ),
    );
  });

  it("asks for nothing when the row it is on stands for one message", async () => {
    windowFor.mockImplementation(async (request) => page(request.offset, 3));
    renderList();
    await settled();

    fireEvent.keyDown(screen.getByRole("listbox"), { key: "ArrowRight" });
    expect(conversationFor).not.toHaveBeenCalled();
  });

  it("opens each message of a conversation as the arrows reach it", async () => {
    // Walking through a conversation is reading it. A selection that moved without the reader
    // following would be the list and the reader disagreeing about what is being read.
    aListWithAConversation();
    const onOpen = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={onOpen}
        />
      </I18nProvider>,
    );
    await settled();
    await openTheConversation();
    const list = await chooseTheFirstRow();
    onOpen.mockClear();

    fireEvent.keyDown(list, { key: "ArrowDown" });
    await waitFor(() =>
      expect(onOpen).toHaveBeenCalledWith({ messageId: "a", folderId: "1" }),
    );

    fireEvent.keyDown(list, { key: "ArrowDown" });
    await waitFor(() =>
      expect(onOpen).toHaveBeenCalledWith({ messageId: "b", folderId: "1" }),
    );
  });

  it("keeps the message the selection is on inside a conversation, on Enter", async () => {
    // Enter is a choice like a click, of what the selection is on: the message inside the
    // conversation, and never the one its row shows.
    aListWithAConversation();
    const onOpen = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={onOpen}
        />
      </I18nProvider>,
    );
    await settled();
    await openTheConversation();

    const list = await chooseTheFirstRow();
    fireEvent.keyDown(list, { key: "ArrowDown" });
    await waitFor(() =>
      expect(onOpen).toHaveBeenLastCalledWith({
        messageId: "a",
        folderId: "1",
      }),
    );

    fireEvent.keyDown(list, { key: "Enter" });
    await new Promise((resolve) => setTimeout(resolve, 20));

    expect(onOpen).toHaveBeenLastCalledWith({ messageId: "a", folderId: "1" });
    expect(list.getAttribute("aria-activedescendant")).toBe(
      "message-list-row-0-inside-0",
    );
  });

  it("walks out of a conversation whose newest message is also its row's, however often the window draws it", async () => {
    // The newest message of an open conversation is shown twice: inside it, and as its row. Found
    // on the row whenever anything draws the list again -- the window does, with a new question,
    // on every message opened -- the next arrow would walk back into the conversation instead of
    // out of it, for ever.
    aListWithAConversation();
    function Reading() {
      const [, setOpened] = useState<unknown>(null);
      return (
        <I18nProvider initial="en">
          <MessageList
            scope={{ kind: "folder", folderId: "1" }}
            onOpen={setOpened}
          />
        </I18nProvider>
      );
    }
    render(<Reading />);
    await settled();
    await openTheConversation();

    const list = await chooseTheFirstRow();
    for (const at of [0, 1, 2]) {
      fireEvent.keyDown(list, { key: "ArrowDown" });
      await waitFor(() =>
        expect(list.getAttribute("aria-activedescendant")).toBe(
          `message-list-row-0-inside-${at}`,
        ),
      );
    }
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(list.getAttribute("aria-activedescendant")).toBe(
      "message-list-row-0-inside-2",
    );

    fireEvent.keyDown(list, { key: "ArrowDown" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-1",
      ),
    );
  });

  it("does not throw a message away from inside a conversation", async () => {
    // Filing plays a row out of the list and takes it out of the count, and a message hanging
    // under a row is neither. The key doing half of that would leave a row saying three where two
    // are drawn.
    aListWithAConversation();
    renderList();
    await settled();
    await openTheConversation();

    const list = await chooseTheFirstRow();
    fireEvent.keyDown(list, { key: "ArrowDown" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-0-inside-0",
      ),
    );

    fireEvent.keyDown(list, { key: "Delete" });
    expect(deleting).not.toHaveBeenCalled();
  });

  it("comes back out onto the row when the conversation it was inside closes", async () => {
    // A conversation closes for reasons of its own, and what was selected inside it is then a
    // message the list does not draw.
    aListWithAConversation();
    renderList();
    await settled();
    await openTheConversation();

    const list = await chooseTheFirstRow();
    fireEvent.keyDown(list, { key: "ArrowDown" });
    fireEvent.keyDown(list, { key: "ArrowDown" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-0-inside-1",
      ),
    );

    fireEvent.click(screen.getByLabelText("3 messages in this conversation"));
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-0",
      ),
    );
  });

  it("shows what stopped an instruction, on the row it was about", async () => {
    // The application promises that what it could not carry out reaches a person rather than being
    // dropped. This is the only place a person can see that.
    windowFor.mockImplementation(pageWithAStop("messageIsNotThere"));
    renderList();

    expect(
      await screen.findByText("That message is no longer in this folder"),
    ).toBeTruthy();
  });

  it("explains a reason it has no words for rather than saying nothing", async () => {
    // Written by a newer version. Saying nothing hides an instruction a person has to decide
    // about; naming a specific wrong reason sends them somewhere pointless.
    windowFor.mockImplementation(pageWithAStop("some-newer-reason"));
    renderList();

    expect(await screen.findByText("The server would not do it")).toBeTruthy();
  });

  it("offers a way out of the explanation, not only the explanation", async () => {
    // An explanation with nothing to do about it is a dead end rather than a message.
    asking.mockResolvedValue(undefined);
    windowFor.mockImplementation(pageWithAStop("theServerRefused"));
    const opened = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={opened}
        />
      </I18nProvider>,
    );
    await screen.findByText("The server would not do it");
    const announced = opened.mock.calls.length;

    fireEvent.click(screen.getByRole("button", { name: "Try again" }));

    expect(asking).toHaveBeenCalledWith(expect.any(String), "1");
    expect(opened.mock.calls.length).toBe(announced);
  });

  it("keeps the dot and the retry link when a folder number is a large one", async () => {
    // A folder number carries the file the folder is kept in, so it outgrows what a 32-bit field
    // holds and what a JavaScript number holds exactly. Arriving as nothing at all, it would leave
    // the row a dot nobody could press and no way to try a stopped action again.
    const huge = "9007199254740993";
    marking.mockResolvedValue(1);
    asking.mockResolvedValue(undefined);
    windowFor.mockImplementation(async (request) => {
      const window = page(request.offset, 3);
      window.rows = window.rows.map((row, position) => ({
        ...row,
        folderId: huge,
        stopped: position === 0 ? "theServerRefused" : null,
      }));
      return window;
    });
    render(
      <I18nProvider initial="en">
        <MessageList scope={{ kind: "folder", folderId: huge }} />
      </I18nProvider>,
    );
    await settled();

    fireEvent.click(
      screen.getAllByRole("button", { name: /Mark as/ })[0] as HTMLElement,
    );
    expect(marking).toHaveBeenCalledWith(
      expect.any(String),
      huge,
      expect.any(Boolean),
    );

    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(asking).toHaveBeenCalledWith(expect.any(String), huge);
  });

  it("names an account whose mail could not be read instead of leaving it out", async () => {
    // The mail is in a file per account, so one file that will not open costs one account. A list
    // that came back short without saying so would be trusted and should not be.
    windowFor.mockImplementation(async (request) => {
      const page_ = page(request.offset, 3);
      return { ...page_, notAnswering: ["work@example.com"] };
    });
    renderList();
    await settled();

    const said = await screen.findByRole("status");
    expect(said.textContent).toContain("work@example.com");
    // And the mail that could be read is still there.
    expect(screen.getAllByRole("option").length).toBeGreaterThan(0);
  });

  it("names each account in its own direction in a window that runs right to left", async () => {
    // Joined around the addresses rather than through them: a list isolated as a whole takes its
    // direction from its first address and puts every conjunction beside the wrong one.
    windowFor.mockImplementation(async (request) => ({
      ...page(request.offset, 3),
      notAnswering: ["zeta@example.com", "kappa@example.net"],
    }));
    renderList(undefined, "ar");
    await settled();

    const said = (await screen.findByRole("status")).textContent ?? "";
    expect(said).toContain("\u2068zeta@example.com\u2069");
    expect(said).toContain("\u2068kappa@example.net\u2069");
  });

  it("says nothing about a row nothing stopped on", async () => {
    windowFor.mockImplementation(async (request) => page(request.offset, 3));
    renderList();
    await settled();

    expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
  });

  it("marks a message read from the dot that shows it, without opening it", async () => {
    // The thing showing the state is the thing that sets it. And the click must not reach the row:
    // opening a message is what marks it read by accident.
    marking.mockResolvedValue(1);
    windowFor.mockImplementation(async (request) => page(request.offset, 3));
    const opened = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={opened}
        />
      </I18nProvider>,
    );
    await settled();

    // The list announces the row it opens on, so what matters is that the click adds nothing to
    // that — not that nothing was ever opened.
    const announced = opened.mock.calls.length;

    fireEvent.click(
      screen.getAllByRole("button", { name: "Mark as read" })[0] as HTMLElement,
    );

    expect(marking).toHaveBeenCalledWith(expect.any(String), "1", true);
    expect(opened.mock.calls.length).toBe(announced);
  });

  it("says so when opening a message is what marked it read", async () => {
    // Nobody asked for it, so nobody is expected to guess that the dot beside a read row — drawn
    // as nothing at all — is the way back.
    marking.mockResolvedValue(1);
    // Every row unread, so the one that is clicked is one that opening changes.
    windowFor.mockImplementation(async (request) => {
      const window = page(request.offset, 3);
      return {
        ...window,
        rows: window.rows.map((row) => ({ ...row, unread: true })),
      };
    });
    const filed = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={vi.fn()}
          onFiled={filed}
        />
      </I18nProvider>,
    );
    await settled();

    fireEvent.click(screen.getAllByRole("option")[1] as HTMLElement);

    await waitFor(() =>
      expect(filed).toHaveBeenCalledWith({
        messageId: expect.any(String),
        folderId: "1",
        what: "read",
      }),
    );
  });

  it("says nothing when the dot is what marked it read", async () => {
    // They pressed the thing that shows the state, and it is still under their finger.
    marking.mockResolvedValue(1);
    windowFor.mockImplementation(async (request) => page(request.offset, 3));
    const filed = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={vi.fn()}
          onFiled={filed}
        />
      </I18nProvider>,
    );
    await settled();
    filed.mockClear();

    fireEvent.click(
      screen.getAllByRole("button", { name: "Mark as read" })[0] as HTMLElement,
    );

    expect(filed).not.toHaveBeenCalled();
  });

  it("shows the message read before the core has answered", async () => {
    // The core would answer the same thing; what this saves is the wait, at the one moment where
    // a delay is felt — right under the finger that just clicked.
    let answer = () => {};
    marking.mockImplementation(
      () =>
        new Promise<number>((resolve) => {
          answer = () => resolve(1);
        }),
    );
    windowFor.mockImplementation(async (request) => page(request.offset, 3));
    renderList();
    await settled();

    // Counted rather than merely present: the page holds rows that were already read, and one of
    // their dots would satisfy "is there one" without this one having changed at all.
    const unreadBefore = screen.getAllByRole("button", {
      name: "Mark as read",
    }).length;
    expect(unreadBefore).toBeGreaterThan(0);

    fireEvent.click(
      screen.getAllByRole("button", { name: "Mark as read" })[0] as HTMLElement,
    );

    // Still waiting on the core, and the dot already says read.
    expect(
      screen.queryAllByRole("button", { name: "Mark as read" }).length,
    ).toBe(unreadBefore - 1);
    answer();
  });

  it("changes the row that was clicked, and only that one", async () => {
    // Every test above clicks the first unread row, so a change that always landed on the first
    // row would look exactly the same. This one clicks another.
    marking.mockResolvedValue(1);
    windowFor.mockImplementation(async (request) => page(request.offset, 30));
    renderList();
    await settled();

    const dots = screen.getAllByRole("button", { name: "Mark as read" });
    expect(dots.length).toBeGreaterThan(1);

    const first = dots[0] as HTMLElement;
    fireEvent.click(dots[1] as HTMLElement);

    expect(first.getAttribute("aria-label")).toBe("Mark as read");
    expect(screen.getAllByRole("button", { name: "Mark as read" }).length).toBe(
      dots.length - 1,
    );
  });

  it("puts the dot back when the write did not happen", async () => {
    // Nothing reached the disk, so nothing may be left looking as though it had.
    marking.mockRejectedValue(new Error("no"));
    windowFor.mockImplementation(async (request) => page(request.offset, 3));
    renderList();
    await settled();

    const unreadBefore = screen.getAllByRole("button", {
      name: "Mark as read",
    }).length;

    fireEvent.click(
      screen.getAllByRole("button", { name: "Mark as read" })[0] as HTMLElement,
    );
    expect(
      screen.queryAllByRole("button", { name: "Mark as read" }).length,
    ).toBe(unreadBefore - 1);

    await waitFor(() =>
      expect(
        screen.getAllByRole("button", { name: "Mark as read" }).length,
      ).toBe(unreadBefore),
    );
  });

  it("shows the rows the core returned", async () => {
    windowFor.mockImplementation(async (request) => page(request.offset, 250));
    renderList();

    expect(await screen.findByText("Subject 0")).toBeTruthy();
    expect(screen.getByText("sender0@example.com")).toBeTruthy();
  });

  it("makes room for the whole set, not just for the window", async () => {
    windowFor.mockImplementation(async (request) => page(request.offset, 250));
    renderList();

    await settled();
    const spacer = screen.getByRole("listbox").firstElementChild as HTMLElement;

    // 250 comfortable rows: the scrollbar describes the set, not the hundred loaded rows. Said as
    // the rule rather than as a number, so changing what a row looks like does not fail a test
    // about how much room the set takes.
    expect(spacer.style.height).toBe(
      `${250 * ROW_HEIGHT.comfortable + 2 * LIST_GUTTER}px`,
    );
  });

  it("shows a message as sender, subject and its opening lines", async () => {
    windowFor.mockImplementation(async () => ({
      rows: [
        {
          inConversation: 1,
          conversationId: null,
          messageId: "m-1",
          folderId: "1",
          stopped: null,
          subject: "Weekly report",
          sender: "Zeta",
          preview: "Numbers are up. Details inside.",
          receivedAt: 1_700_000_000,
          unread: true,
          flagged: false,
          othersFlagged: false,
          leaving: false,
          arriving: false,
        },
      ],
      total: 1,
      viewEpoch: "1",
      notAnswering: [],
    }));
    renderList();

    expect(await screen.findByText("Zeta")).toBeTruthy();
    expect(screen.getByText("Weekly report")).toBeTruthy();
    expect(screen.getByText("Numbers are up. Details inside.")).toBeTruthy();
  });

  it("leaves out the opening lines of a message whose body has not been read", async () => {
    windowFor.mockImplementation(async () => ({
      rows: [
        {
          inConversation: 1,
          conversationId: null,
          messageId: "m-1",
          folderId: "1",
          stopped: null,
          subject: "Envelope only",
          sender: "Zeta",
          preview: null,
          receivedAt: 1_700_000_000,
          unread: false,
          flagged: false,
          othersFlagged: false,
          leaving: false,
          arriving: false,
        },
      ],
      total: 1,
      viewEpoch: "1",
      notAnswering: [],
    }));
    renderList();

    expect(await screen.findByText("Envelope only")).toBeTruthy();
    // Nothing stands in for text that is not there yet.
    expect(screen.getByRole("option").textContent).toContain("Zeta");
  });

  it("packs a message into one line when the reader asked for compact", async () => {
    windowFor.mockImplementation(async () => ({
      rows: [
        {
          inConversation: 1,
          conversationId: null,
          messageId: "m-1",
          folderId: "1",
          stopped: null,
          subject: "Weekly report",
          sender: "Zeta",
          preview: "Numbers are up.",
          receivedAt: 1_700_000_000,
          unread: false,
          flagged: false,
          othersFlagged: false,
          leaving: false,
          arriving: false,
        },
      ],
      total: 1,
      viewEpoch: "1",
      notAnswering: [],
    }));
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          density="compact"
        />
      </I18nProvider>,
    );

    expect(await screen.findByText("Weekly report")).toBeTruthy();
    expect(
      screen.queryByText("Numbers are up."),
      "a compact row is a line per message, not four",
    ).toBeNull();
  });

  it("gives a compact list more rows in the same space", async () => {
    windowFor.mockImplementation(async (request) => page(request.offset, 250));
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          density="compact"
        />
      </I18nProvider>,
    );

    await settled();
    const spacer = screen.getByRole("listbox").firstElementChild as HTMLElement;

    expect(spacer.style.height).toBe(
      `${250 * ROW_HEIGHT.compact + 2 * LIST_GUTTER}px`,
    );
    expect(ROW_HEIGHT.compact).toBeLessThan(ROW_HEIGHT.comfortable);
  });

  it("draws no line into the row that is chosen, or into the one above it", async () => {
    // The highlight is a rounded shape now, and a rule running into a corner is what makes a
    // selection look like a mistake rather than a choice. A line belongs between two rows, so it
    // belongs to neither of them when one is the chosen one.
    windowFor.mockImplementation(async (request) => page(request.offset, 250));
    renderList();
    await settled();

    // Moved off the first row on purpose: the list starts on it, and a row with nothing above it
    // cannot show whether the line above a selection is left out.
    fireEvent.click(screen.getAllByRole("option")[3] as HTMLElement);

    const rows = screen.getAllByRole("option");
    const chosen = rows.findIndex(
      (row) => row.getAttribute("aria-selected") === "true",
    );

    expect(
      chosen,
      "the selection has to sit where it has neighbours on both sides",
    ).toBe(3);
    expect(
      rows[chosen]?.hasAttribute("data-separated"),
      "under the chosen row",
    ).toBe(false);
    expect(
      rows[chosen - 1]?.hasAttribute("data-separated"),
      "above the chosen row",
    ).toBe(false);
    expect(
      rows[chosen + 1]?.hasAttribute("data-separated"),
      "under the row below",
    ).toBe(true);
    // And every ordinary row still has one, or the list would have no lines at all.
    expect(
      rows.filter((row) => row.hasAttribute("data-separated")).length,
    ).toBeGreaterThan(0);
  });

  it("puts no line under the last message, because there is nothing under it", async () => {
    windowFor.mockImplementation(async (request) => page(request.offset, 3));
    renderList();
    await settled();

    const rows = screen.getAllByRole("option");

    expect(rows).toHaveLength(3);
    expect(rows[2]?.hasAttribute("data-separated")).toBe(false);
    expect(rows[1]?.hasAttribute("data-separated")).toBe(true);
  });

  it("leaves the same gap above the first message as below the last", async () => {
    // A chosen first row flush against the top edge reads as cut off rather than as chosen.
    windowFor.mockImplementation(async (request) => page(request.offset, 3));
    renderList();
    await settled();

    const spacer = screen.getByRole("listbox").firstElementChild as HTMLElement;
    const first = screen.getAllByRole("option")[0] as HTMLElement;

    expect(first.style.transform).toBe(`translateY(${LIST_GUTTER}px)`);
    expect(spacer.style.height).toBe(
      `${3 * ROW_HEIGHT.comfortable + 2 * LIST_GUTTER}px`,
    );
  });

  it("keeps a hundred thousand messages out of the DOM", async () => {
    windowFor.mockImplementation(async (request) =>
      page(request.offset, 100_000),
    );
    renderList();

    await settled();
    const rendered = screen.getAllByRole("option");

    // Only the visible rows exist; the rest of the hundred thousand are height, not elements.
    expect(rendered.length).toBeGreaterThan(0);
    expect(rendered.length).toBeLessThan(100);
  });

  it("moves the active row with the keyboard instead of moving focus", async () => {
    windowFor.mockImplementation(async (request) => page(request.offset, 250));
    renderList();
    await settled();

    const list = screen.getByRole("listbox");
    expect(list.getAttribute("aria-activedescendant")).toBeNull();

    await chooseTheFirstRow();
    fireEvent.keyDown(list, { key: "ArrowDown" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-1",
      ),
    );

    // Focus stays on the list: the row it points at is unmounted as soon as it scrolls away.
    expect(document.activeElement).not.toBe(
      screen.getByText("Subject 1").closest("[role=option]"),
    );
  });

  it("does not walk past the ends of the list", async () => {
    windowFor.mockImplementation(async (request) => page(request.offset, 3));
    renderList();
    await settled();

    const list = await chooseTheFirstRow();
    fireEvent.keyDown(list, { key: "ArrowUp" });
    expect(list.getAttribute("aria-activedescendant")).toBe(
      "message-list-row-0",
    );

    fireEvent.keyDown(list, { key: "End" });
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-2",
      ),
    );
  });

  it("opens nothing until somebody chooses a message", async () => {
    // Coming into a mailbox is not reading anything in it. A first row highlighted and opened by
    // itself would put a message nobody chose in front of the person, still counted as unread.
    windowFor.mockImplementation(async (request) => page(request.offset, 250));
    const onOpen = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={onOpen}
        />
      </I18nProvider>,
    );
    await settled();

    expect(onOpen).not.toHaveBeenCalled();
    expect(marking).not.toHaveBeenCalled();
    expect(
      screen
        .getAllByRole("option")
        .filter((row) => row.getAttribute("aria-selected") === "true"),
    ).toHaveLength(0);
    expect(
      screen.getByRole("listbox").getAttribute("aria-activedescendant"),
    ).toBeNull();
  });

  it("opens a message once, however often the list re-renders", async () => {
    // Opening a message reads it from the server. Announcing the same one again on every render
    // would be a fetch per render.
    windowFor.mockImplementation(async (request) => page(request.offset, 250));
    const onOpen = vi.fn();
    const { rerender } = render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={onOpen}
        />
      </I18nProvider>,
    );
    fireEvent.click(await screen.findByText("Subject 2"));
    await waitFor(() =>
      expect(onOpen).toHaveBeenCalledWith({ messageId: "3", folderId: "1" }),
    );

    rerender(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={onOpen}
        />
      </I18nProvider>,
    );

    expect(onOpen).toHaveBeenCalledTimes(1);
  });

  it("leaves the message being read as it is on Enter, the way a click on its row does", async () => {
    windowFor.mockImplementation(async (request) => page(request.offset, 250));
    const onOpen = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={onOpen}
        />
      </I18nProvider>,
    );
    await settled();

    const list = await chooseTheFirstRow();
    fireEvent.keyDown(list, { key: "ArrowDown" });
    await waitFor(() =>
      expect(onOpen).toHaveBeenCalledWith({ messageId: "2", folderId: "1" }),
    );
    onOpen.mockClear();
    marking.mockClear();
    fireEvent.keyDown(list, { key: "Enter" });
    await new Promise((resolve) => setTimeout(resolve, 20));

    expect(onOpen).not.toHaveBeenCalled();
    expect(marking).not.toHaveBeenCalled();
    expect(list.getAttribute("aria-activedescendant")).toBe(
      "message-list-row-1",
    );
  });

  it("opens the row that was clicked", async () => {
    windowFor.mockImplementation(async (request) => page(request.offset, 250));
    const onOpen = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={onOpen}
        />
      </I18nProvider>,
    );

    fireEvent.click(await screen.findByText("Subject 3"));

    expect(onOpen).toHaveBeenCalledWith({ messageId: "4", folderId: "1" });
  });

  it("lets go of what it had chosen when something it does not hold is chosen", async () => {
    // A message sent from this device, opened above the list in the folder for sent mail: a row
    // still drawn as chosen would say the reader shows it.
    windowFor.mockImplementation(async (request) => page(request.offset, 250));
    const onOpen = vi.fn();
    // A new hand each time it is drawn, as a caller writing it inline gives: the list must not
    // take a new hand for a new choice.
    const list = (chosenElsewhere: number) => (
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={(opened) => onOpen(opened)}
          chosenElsewhere={chosenElsewhere}
        />
      </I18nProvider>
    );
    const { rerender } = render(list(0));
    fireEvent.click(await screen.findByText("Subject 2"));
    await waitFor(() =>
      expect(onOpen).toHaveBeenLastCalledWith({ messageId: "3", folderId: "1" }),
    );
    expect(screen.getByRole("listbox").getAttribute("aria-activedescendant")).toBe(
      "message-list-row-2",
    );

    rerender(list(1));

    await waitFor(() => expect(onOpen).toHaveBeenLastCalledWith(null));
    expect(screen.queryByRole("option", { selected: true })).toBeNull();
    expect(
      screen.getByRole("listbox").hasAttribute("aria-activedescendant"),
    ).toBe(false);

    // Once for each choice made elsewhere: a row chosen here afterwards stays chosen, however
    // often the list is drawn again.
    fireEvent.click(screen.getByText("Subject 4"));
    await waitFor(() =>
      expect(onOpen).toHaveBeenLastCalledWith({ messageId: "5", folderId: "1" }),
    );
    rerender(list(1));
    await new Promise((resolve) => setTimeout(resolve, 20));

    expect(onOpen).toHaveBeenLastCalledWith({ messageId: "5", folderId: "1" });
    expect(
      screen.getByRole("option", { selected: true }).textContent,
    ).toContain("Subject 4");
  });

  it("shows what the caller provides when the folder is empty", async () => {
    windowFor.mockImplementation(async () => page(0, 0));
    renderList(<p>Connect your first inbox</p>);

    expect(await screen.findByText("Connect your first inbox")).toBeTruthy();
  });

  it("explains a failure in the interface language", async () => {
    windowFor.mockRejectedValue({
      code: "storageUnavailable",
      message: "unavailable",
      path: null,
    });
    renderList();

    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(
      screen.getByText("The local database could not be opened"),
    ).toBeTruthy();
  });
});

describe("filing a message away", () => {
  /** Renders with a way to say a message has just been filed, the way the reader does. */
  function renderFilable(rows: number) {
    marking.mockResolvedValue(1);
    windowFor.mockImplementation(async (request) => page(request.offset, rows));
    const opened = vi.fn();

    let filed: {
      messageId: string;
      state: "gone" | "back";
      folderId?: string;
    } | null = null;
    let generation = 0;
    const view = render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={opened}
          generation={0}
        />
      </I18nProvider>,
    );

    const draw = () =>
      view.rerender(
        <I18nProvider initial="en">
          <MessageList
            scope={{ kind: "folder", folderId: "1" }}
            onOpen={opened}
            filed={filed}
            generation={generation}
          />
        </I18nProvider>,
      );

    const file = (messageId: string, folderId?: string) => {
      filed = { messageId, state: "gone", folderId };
      draw();
    };

    const putBack = (messageId: string) => {
      filed = { messageId, state: "back" };
      draw();
    };

    /** A pass reports that the index changed, which is what makes the list read itself again. */
    const passed = () => {
      generation += 1;
      draw();
    };

    return { opened, file, putBack, passed };
  }

  /** Selects a row by clicking its subject, which is what sets the direction of travel. */
  function goTo(index: number) {
    fireEvent.click(screen.getByText(`Subject ${index}`));
  }

  it("lands on the message below when that is the way the reader was going", async () => {
    const { opened, file } = renderFilable(6);
    await settled();

    goTo(1);
    goTo(2);
    file("3");

    // Rows are numbered from one, so "Subject 2" is the message with identifier "3".
    // Read at once rather than eventually: the message being read has to change under the finger,
    // not when the row has finished sliding away.
    expect(
      opened.mock.calls[opened.mock.calls.length - 1]?.[0]?.messageId,
    ).toBe("4");
  });

  it("lands on the message above when the reader was going the other way", async () => {
    const { opened, file } = renderFilable(6);
    await settled();

    goTo(4);
    goTo(2);
    file("3");

    // Read at once rather than eventually: the message being read has to change under the finger,
    // not when the row has finished sliding away.
    expect(
      opened.mock.calls[opened.mock.calls.length - 1]?.[0]?.messageId,
    ).toBe("2");
  });

  it("goes the other way at the top of the folder, there being nothing above", async () => {
    const { opened, file } = renderFilable(6);
    await settled();

    goTo(3);
    goTo(0);
    file("1");

    // Read at once rather than eventually: the message being read has to change under the finger,
    // not when the row has finished sliding away.
    expect(
      opened.mock.calls[opened.mock.calls.length - 1]?.[0]?.messageId,
    ).toBe("2");
  });

  it("goes the other way at the end of the folder, there being nothing below", async () => {
    const { opened, file } = renderFilable(3);
    await settled();

    goTo(1);
    goTo(2);
    file("3");

    // Read at once rather than eventually: the message being read has to change under the finger,
    // not when the row has finished sliding away.
    expect(
      opened.mock.calls[opened.mock.calls.length - 1]?.[0]?.messageId,
    ).toBe("2");
  });

  it("closes the list up over the message, without waiting for any server", async () => {
    const { file } = renderFilable(4);
    await settled();

    goTo(1);
    file("2");

    // It plays its way out first: taking it away under the animation is what makes a list flicker.
    expect(screen.queryByText("Subject 1")).toBeTruthy();
    await waitFor(() => expect(screen.queryByText("Subject 1")).toBeNull());
    expect(screen.queryByText("Subject 3")).toBeTruthy();
  });

  it("leaves the copy of a message that sits in another folder where it is", async () => {
    // A notification's button files the copy in the inbox, whatever folder the window shows, and
    // the same message can sit in this one as well.
    const { opened, file } = renderFilable(4);
    await settled();

    goTo(1);
    file("2", "2");
    await act(() => new Promise((done) => setTimeout(done, LEAVING_MS * 2)));

    expect(screen.queryByText("Subject 1")).toBeTruthy();
    expect(
      opened.mock.calls[opened.mock.calls.length - 1]?.[0]?.messageId,
    ).toBe("2");

    // Its copy here, filed, goes as any other does.
    file("2", "1");
    await waitFor(() => expect(screen.queryByText("Subject 1")).toBeNull());
  });

  it("leaves nothing open when the folder had one message and it has gone", async () => {
    const { opened, file } = renderFilable(1);
    await settled();

    goTo(0);
    file("1");

    expect(opened.mock.calls[opened.mock.calls.length - 1]?.[0]).toBeNull();
  });

  it("sees both out when a second is filed while the first is still sliding", async () => {
    // The wait belongs to the row, not to the last thing asked for. Tied to the effect, filing a
    // second message cancelled the first one's wait and left its row in the list for good —
    // invisible, still counted, still taking its place.
    const { file } = renderFilable(5);
    await settled();

    goTo(1);
    file("2");
    file("3");

    // Both, in one wait: two rows leaving are two timers, and a machine running the whole suite at
    // once can be slow enough that checking the second one the instant the first has gone is a
    // race the test loses rather than a defect it found.
    await waitFor(
      () => {
        expect(screen.queryByText("Subject 1")).toBeNull();
        expect(screen.queryByText("Subject 2")).toBeNull();
      },
    );
    expect(screen.queryByText("Subject 4")).toBeTruthy();
  });

  it("leaves the selection where it was picked when the row above it leaves", async () => {
    const { opened, file } = renderFilable(6);
    await settled();

    goTo(1);
    file("2");
    // Picked while the filed row is still sliding: every position below it moves up when it goes,
    // and a correction that only knew about its own choice left this one message too far down.
    goTo(4);
    expect(
      opened.mock.calls[opened.mock.calls.length - 1]?.[0]?.messageId,
    ).toBe("5");

    await waitFor(() => expect(screen.queryByText("Subject 1")).toBeNull());

    expect(
      opened.mock.calls[opened.mock.calls.length - 1]?.[0]?.messageId,
    ).toBe("5");
  });

  it("does not drag somebody off their row when a different message is filed", async () => {
    const { opened, file } = renderFilable(6);
    await settled();

    goTo(4);
    const onIt = opened.mock.calls[opened.mock.calls.length - 1]?.[0];

    file("2");

    expect(opened.mock.calls[opened.mock.calls.length - 1]?.[0]).toBe(onIt);
    await waitFor(() => expect(screen.queryByText("Subject 1")).toBeNull());
    expect(opened.mock.calls[opened.mock.calls.length - 1]?.[0]).toBe(onIt);
  });

  it("shows the row again when the way back is taken while it is still sliding", async () => {
    const { file, putBack } = renderFilable(4);
    await settled();

    goTo(1);
    file("2");
    putBack("2");

    // Both halves: back in the list, and drawn rather than painted invisible where it sits.
    await new Promise((resume) => setTimeout(resume, 260));
    const row = screen.getByText("Subject 1").closest("[role=option]");
    expect(row?.querySelector(".opacity-0")).toBeNull();
    expect(screen.getByText("Subject 1")).toBeTruthy();
  });

  it("keeps a filed row out while an unrelated change moves the epoch", async () => {
    // The core keeps a filed message in its window, marked as leaving, until the server has
    // answered — and the epoch moves for any change in the folder at all. Forgetting what has been
    // filed whenever the epoch moves put the row somebody just archived straight back on screen.
    const { file, passed } = renderFilable(4);
    await settled();

    goTo(1);
    file("2");
    await waitFor(() => expect(screen.queryByText("Subject 1")).toBeNull());

    // The same rows under a new epoch: nothing about the filed message has reached the server yet.
    windowFor.mockImplementation(async (request) => ({
      ...page(request.offset, 4),
      viewEpoch: "2",
      notAnswering: [],
    }));
    const asked = windowFor.mock.calls.length;
    passed();

    await waitFor(() =>
      expect(windowFor.mock.calls.length).toBeGreaterThan(asked),
    );
    expect(screen.queryByText("Subject 1")).toBeNull();
    expect(screen.queryByText("Subject 2")).toBeTruthy();
  });

  it("lets a filed row finish sliding out when the list is read again meanwhile", async () => {
    // The index changes as soon as the press is written down, and the list reads itself again
    // while the row is on its way out: taken out then, it would vanish halfway through its slide.
    const { file, passed } = renderFilable(4);
    await settled();
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });

    file("2");
    windowFor.mockImplementation(async (request) => {
      const answer = page(request.offset, 4);
      return {
        ...answer,
        rows: answer.rows.map((row) =>
          row.messageId === "2"
            ? { ...row, leaving: true }
            : row.messageId === "4"
              ? { ...row, subject: "Subject 3, read again" }
              : row,
        ),
        viewEpoch: "2",
      };
    });
    passed();
    // Nothing that waits on the clock while it is held: the testing library's own waiting does.
    await act(async () => {});

    // Read again, with the row still on its way out.
    expect(screen.getByText("Subject 3, read again")).toBeTruthy();
    expect(screen.getByText("Subject 1")).toBeTruthy();
    act(() => {
      vi.advanceTimersByTime(LEAVING_MS);
    });
    expect(screen.queryByText("Subject 1")).toBeNull();
  });

  it("moves the rows underneath rather than redrawing them in place", async () => {
    // The difference between a list that closes up and one that jerks. Keyed by position, the box
    // at each place just starts drawing the next message and everything below jumps a row's height
    // in one frame; keyed by the message, the same box stays and only its place changes, which is
    // something that can be animated.
    const { file } = renderFilable(5);
    await settled();

    goTo(1);
    const below = screen.getByText("Subject 3").closest("[role=option]");

    file("2");
    await waitFor(() => expect(screen.queryByText("Subject 1")).toBeNull());

    expect(screen.getByText("Subject 3").closest("[role=option]")).toBe(below);
  });

  it("offers what can be done to a message on the row that shows it", async () => {
    // The first button opens the message, so the menu is on the second one.
    renderFilable(5);
    await settled();

    fireEvent.contextMenu(screen.getByText("Subject 0"));

    expect(
      await screen.findByRole("menuitem", { name: "Move to trash" }),
    ).toBeTruthy();
    expect(screen.getByRole("menuitem", { name: "Archive" })).toBeTruthy();
  });

  it("throws a message away from the menu the same way the key does", async () => {
    // The same call through the same function. Two paths is how a control that looks the same
    // starts leaving the list differently from its twin.
    deleting.mockResolvedValue(true);
    renderFilable(5);
    await settled();

    fireEvent.contextMenu(screen.getByText("Subject 2"));
    fireEvent.click(
      await screen.findByRole("menuitem", { name: "Move to trash" }),
    );

    await waitFor(() => expect(deleting).toHaveBeenCalledWith("3", "1", false));
  });

  it("files a message away from the menu", async () => {
    archiving.mockResolvedValue(true);
    renderFilable(5);
    await settled();

    fireEvent.contextMenu(screen.getByText("Subject 1"));
    fireEvent.click(await screen.findByRole("menuitem", { name: "Archive" }));

    await waitFor(() => expect(archiving).toHaveBeenCalledWith("2", "1"));
  });

  /** A list that tells the window what was filed from it, and how. */
  function renderTelling() {
    marking.mockResolvedValue(1);
    windowFor.mockImplementation(async (request) => page(request.offset, 3));
    const filed = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={vi.fn()}
          onFiled={filed}
        />
      </I18nProvider>,
    );
    return filed;
  }

  it("says a message filed from its row went to the archive", async () => {
    // What the window is told is what the line under the list says. Told it was deleted, the line
    // said the message had gone to the trash while the account's archive held it.
    archiving.mockResolvedValue(true);
    const filed = renderTelling();
    await settled();

    fireEvent.contextMenu(screen.getByText("Subject 1"));
    fireEvent.click(await screen.findByRole("menuitem", { name: "Archive" }));

    await waitFor(() =>
      expect(filed).toHaveBeenCalledWith({
        messageId: "2",
        folderId: "1",
        what: "archived",
      }),
    );
    expect(filed).not.toHaveBeenCalledWith(
      expect.objectContaining({ what: "deleted" }),
    );
  });

  it("says a message thrown away from its row went to the trash", async () => {
    deleting.mockResolvedValue(true);
    const filed = renderTelling();
    await settled();

    fireEvent.contextMenu(screen.getByText("Subject 2"));
    fireEvent.click(
      await screen.findByRole("menuitem", { name: "Move to trash" }),
    );

    await waitFor(() =>
      expect(filed).toHaveBeenCalledWith({
        messageId: "3",
        folderId: "1",
        what: "deleted",
      }),
    );
  });

  it("throws the selected message away on the key every system throws things away with", async () => {
    deleting.mockResolvedValue(true);
    const { opened, file } = renderFilable(5);
    void file;
    await settled();

    goTo(2);
    fireEvent.keyDown(screen.getByRole("listbox"), { key: "Delete" });

    await waitFor(() => expect(deleting).toHaveBeenCalledWith("3", "1", false));
    void opened;
  });

  it("reads Backspace the same way, because that is the Delete key on a Mac", async () => {
    deleting.mockResolvedValue(true);
    renderFilable(5);
    await settled();

    goTo(2);
    fireEvent.keyDown(screen.getByRole("listbox"), { key: "Backspace" });

    await waitFor(() => expect(deleting).toHaveBeenCalledWith("3", "1", false));
  });

  it("throws one message away however long the key is held down", async () => {
    let answer = () => {};
    deleting.mockImplementation(
      () =>
        new Promise<boolean>((resolve) => {
          answer = () => resolve(true);
        }),
    );
    renderFilable(5);
    await settled();

    goTo(2);
    const list = screen.getByRole("listbox");
    fireEvent.keyDown(list, { key: "Delete" });
    fireEvent.keyDown(list, { key: "Delete" });
    fireEvent.keyDown(list, { key: "Delete" });

    expect(deleting).toHaveBeenCalledTimes(1);
    answer();
  });

  it("puts it back when the filing was taken back", async () => {
    const { file, putBack } = renderFilable(4);
    await settled();

    goTo(1);
    file("2");
    await waitFor(() => expect(screen.queryByText("Subject 1")).toBeNull());

    putBack("2");

    expect(await screen.findByText("Subject 1")).toBeTruthy();
  });
});

describe("reading a message", () => {
  it("marks a message read when somebody opens it", async () => {
    marking.mockResolvedValue(1);
    windowFor.mockImplementation(async (request) => page(request.offset, 6));
    renderList();
    await settled();

    // Row 5 is unread in this page, and clicking it is opening it.
    fireEvent.click(screen.getByText("Subject 5"));

    await waitFor(() => expect(marking).toHaveBeenCalledWith("6", "1", true));
  });

  it("opens nothing and marks nothing by being come into", async () => {
    // Row 0 is unread and is where the list starts. Coming into a folder must neither read its
    // newest message for the person nor put it in front of them.
    marking.mockResolvedValue(1);
    windowFor.mockImplementation(async (request) => page(request.offset, 6));
    const onOpen = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={onOpen}
        />
      </I18nProvider>,
    );
    await settled();

    await new Promise((resume) => setTimeout(resume, 50));
    expect(marking).not.toHaveBeenCalled();
    expect(onOpen).not.toHaveBeenCalled();
  });

  it("opens a row clicked while nothing was chosen, and reads it once", async () => {
    // A click on a row is choosing it, and choosing a message opens it and reads it — once. A
    // second click on the same row moves nothing, so it opens and reads nothing either.
    marking.mockResolvedValue(1);
    windowFor.mockImplementation(async (request) => page(request.offset, 6));
    const onOpen = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={onOpen}
        />
      </I18nProvider>,
    );
    await settled();

    fireEvent.click(screen.getByText("Subject 0"));
    await waitFor(() =>
      expect(onOpen).toHaveBeenCalledWith({ messageId: "1", folderId: "1" }),
    );
    expect(marking).toHaveBeenCalledTimes(1);
    expect(marking).toHaveBeenCalledWith("1", "1", true);
    expect(
      screen.getByText("Subject 0").closest("[role=option]")?.className,
    ).not.toContain("font-semibold");

    // Clicked again: it is open and read already. One the person set unread with the dot stays
    // unread, because that is what the dot is for.
    fireEvent.click(screen.getByText("Subject 0"));
    await new Promise((resume) => setTimeout(resume, 20));
    expect(onOpen).toHaveBeenCalledTimes(1);
    expect(marking).toHaveBeenCalledTimes(1);
  });

  it("chooses the first message on screen with the first arrow, and reads it", async () => {
    marking.mockResolvedValue(1);
    windowFor.mockImplementation(async (request) => page(request.offset, 6));
    renderList();
    await settled();

    const list = screen.getByRole("listbox");
    for (const key of ["Enter", "Delete", "u", "ArrowLeft", "ArrowRight"]) {
      fireEvent.keyDown(list, { key });
    }
    // The key in U's place on a Russian keyboard is held back as they are, and N's is not the list's.
    expect(fireEvent.keyDown(list, { key: "г", code: "KeyU" })).toBe(false);
    expect(fireEvent.keyDown(list, { key: "т", code: "KeyN" })).toBe(true);
    expect(marking).not.toHaveBeenCalled();
    expect(deleting).not.toHaveBeenCalled();
    expect(list.getAttribute("aria-activedescendant")).toBeNull();

    await chooseTheFirstRow();
    await waitFor(() => expect(marking).toHaveBeenCalledWith("1", "1", true));
  });

  it("chooses the last message on screen when the first arrow points up", async () => {
    windowFor.mockImplementation(async (request) => page(request.offset, 250));
    renderList();
    await settled();

    const list = screen.getByRole("listbox");
    fireEvent.keyDown(list, { key: "ArrowUp" });

    // Six hundred pixels of a hundred-pixel rows, after the gap above the first: rows 0 to 4 are
    // whole on the screen.
    await waitFor(() =>
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-4",
      ),
    );
  });

  it("takes the dot off a message opened inside a conversation", async () => {
    // A message of a conversation is drawn from what was read of the conversation, not from a
    // page, and opening it has to take the dot off there too.
    marking.mockResolvedValue(1);
    windowFor.mockImplementation(async (request) => {
      const page_ = page(request.offset, 3);
      page_.rows = page_.rows.map((row, at) => ({
        ...row,
        inConversation: at === 0 ? 2 : 1,
        conversationId: at === 0 ? "a" : null,
      }));
      return page_;
    });
    conversationFor.mockResolvedValue([
      {
        ...page(0, 1).rows[0],
        messageId: "a",
        subject: "Oldest reply",
        unread: true,
      },
      { ...page(0, 1).rows[0], messageId: "1", subject: "Subject 0" },
    ]);
    renderList();
    await settled();

    fireEvent.click(screen.getByLabelText("2 messages in this conversation"));
    fireEvent.click(await screen.findByText("Oldest reply"));

    await waitFor(() => expect(marking).toHaveBeenCalledWith("a", "1", true));
    expect(screen.getByText("Oldest reply").className).not.toContain(
      "font-semibold",
    );
  });
});

describe("coming back to a mailbox", () => {
  function renderReturningTo(
    returning: {
      messageId: string | null;
      folderId: string | null;
      conversationId?: string | null;
      at: number | null;
      top: number;
    },
    rows: string[],
  ) {
    const returnTo = { conversationId: null, ...returning };
    marking.mockResolvedValue(1);
    windowFor.mockImplementation(async () => {
      const built = page(0, rows.length);
      return {
        ...built,
        rows: built.rows.map((row, at) => ({
          ...row,
          messageId: rows[at] ?? row.messageId,
          unread: true,
        })),
      };
    });
    const onOpen = vi.fn();
    const onPlace = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={onOpen}
          onPlace={onPlace}
          returnTo={returnTo}
        />
      </I18nProvider>,
    );
    return { onOpen, onPlace };
  }

  it("shows the message left open there as chosen, without opening or reading it again", async () => {
    // It is already the message in the reader. Opened again it would be marked read again —
    // and one the person had marked unread would stop being unread by being returned to.
    const { onOpen } = renderReturningTo(
      { messageId: "b", folderId: "1", at: 1, top: 0 },
      ["a", "b", "c"],
    );
    await settled();

    await waitFor(() =>
      expect(
        screen.getByRole("listbox").getAttribute("aria-activedescendant"),
      ).toBe("message-list-row-1"),
    );
    expect(onOpen).not.toHaveBeenCalled();
    expect(marking).not.toHaveBeenCalled();
  });

  it("lets go of a message left open there that has since gone", async () => {
    const { onOpen } = renderReturningTo(
      { messageId: "gone", folderId: "1", at: 1, top: 0 },
      ["a", "b", "c"],
    );
    await settled();

    await waitFor(() => expect(onOpen).toHaveBeenCalledWith(null));
    expect(
      screen.getByRole("listbox").getAttribute("aria-activedescendant"),
    ).toBeNull();
    expect(marking).not.toHaveBeenCalled();
  });

  it("says where the person is, so it can be come back to", async () => {
    const { onPlace } = renderReturningTo(
      { messageId: null, folderId: null, at: null, top: 0 },
      ["a", "b", "c"],
    );
    await settled();

    fireEvent.click(screen.getByText("Subject 2"));

    await waitFor(() =>
      expect(onPlace).toHaveBeenLastCalledWith({
        messageId: "c",
        folderId: "1",
        conversationId: null,
        at: 2,
        held: 3,
        top: 0,
      }),
    );
  });
});

describe("when the index changes underneath", () => {
  function renderWithGeneration(rows: number) {
    marking.mockResolvedValue(1);
    windowFor.mockImplementation(async (request) => page(request.offset, rows));
    const opened = vi.fn();
    const view = render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={opened}
          generation={0}
        />
      </I18nProvider>,
    );

    const changed = (generation: number) =>
      view.rerender(
        <I18nProvider initial="en">
          <MessageList
            scope={{ kind: "folder", folderId: "1" }}
            onOpen={opened}
            generation={generation}
          />
        </I18nProvider>,
      );

    /**
     * A message arrives at the top of the folder, which moves every row down by one.
     *
     * Built out rather than derived from `page`: what this test is about is rows changing places,
     * and a fixture that quietly answers with the same rows is how the defect it is named for
     * shipped green. Everything is unread, so a list that mistakes the shift for an opening is
     * caught marking mail read as well as showing the wrong message.
     */
    const arrives = () => {
      windowFor.mockImplementation(async (request) => {
        const total = rows + 1;
        const held = Math.min(PAGE_SIZE, Math.max(0, total - request.offset));
        return {
          rows: Array.from({ length: held }, (_, position) => {
            const index = request.offset + position;
            const before = index - 1;
            return index === 0
              ? {
                  inConversation: 1,
                  conversationId: null,
                  messageId: "999",
                  folderId: "1",
                  stopped: null,
                  subject: "Just arrived",
                  sender: "new@example.com",
                  preview: null,
                  receivedAt: 1_700_000_100,
                  unread: true,
                  flagged: false,
                  othersFlagged: false,
                  leaving: false,
                  arriving: false,
                }
              : {
                  inConversation: 1,
                  conversationId: null,
                  messageId: `${before + 1}`,
                  folderId: "1",
                  stopped: null,
                  subject: `Subject ${before}`,
                  sender: `sender${before}@example.com`,
                  preview: null,
                  receivedAt: 1_700_000_000 - before * 60,
                  unread: true,
                  flagged: false,
                  othersFlagged: false,
                  leaving: false,
                  arriving: false,
                };
          }),
          total,
          viewEpoch: "2",
          notAnswering: [],
        };
      });
    };

    return { opened, changed, arrives };
  }

  it("keeps the row somebody is on when a pass brings something in", async () => {
    const { opened, changed, arrives } = renderWithGeneration(6);
    await settled();

    fireEvent.click(screen.getByText("Subject 3"));
    expect(
      opened.mock.calls[opened.mock.calls.length - 1]?.[0]?.messageId,
    ).toBe("4");
    marking.mockClear();

    // The pass has to actually bring something in. A window that answers with the same rows under
    // the same epoch proves nothing: no row moves, so a list that does the wrong thing on a shift
    // passes anyway — which is exactly how the defect this test is named for shipped green.
    arrives();
    changed(1);
    await waitFor(() => expect(windowFor.mock.calls.length).toBeGreaterThan(1));

    // Not merely "still selected": the reader must not be handed a different message either, and
    // nothing may be marked read — nobody opened anything.
    await waitFor(() => expect(screen.queryByText("Subject 5")).toBeTruthy());
    expect(
      opened.mock.calls[opened.mock.calls.length - 1]?.[0]?.messageId,
    ).toBe("4");
    expect(marking).not.toHaveBeenCalled();
  });

  it("opens nothing when mail arrives in a mailbox that was empty", async () => {
    // The first message into an empty folder is not put in front of the reader: the person may be
    // reading something else, or nothing at all.
    marking.mockResolvedValue(1);
    let arrived = false;
    windowFor.mockImplementation(async (request) =>
      arrived ? page(request.offset, 1) : page(request.offset, 0),
    );
    const onOpen = vi.fn();
    const view = render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={onOpen}
          generation={0}
        />
      </I18nProvider>,
    );
    await waitFor(() => expect(windowFor).toHaveBeenCalled());

    arrived = true;
    view.rerender(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={onOpen}
          generation={1}
        />
      </I18nProvider>,
    );
    await screen.findByText("Subject 0");
    await new Promise((resume) => setTimeout(resume, 50));

    expect(onOpen).not.toHaveBeenCalled();
    expect(marking).not.toHaveBeenCalled();
  });

  it("lets go of the message being read when a pass takes it away, rather than opening its neighbour", async () => {
    const { opened, changed } = renderWithGeneration(6);
    await settled();

    fireEvent.click(screen.getByText("Subject 3"));
    await waitFor(() =>
      expect(
        opened.mock.calls[opened.mock.calls.length - 1]?.[0]?.messageId,
      ).toBe("4"),
    );
    marking.mockClear();

    // Removed on another device: the pass brings the folder back without it.
    windowFor.mockImplementation(async () => {
      const built = page(0, 5);
      return {
        ...built,
        viewEpoch: "2",
        rows: built.rows.map((row, at) =>
          at < 3 ? row : { ...row, messageId: `${at + 2}` },
        ),
      };
    });
    changed(1);

    await waitFor(() =>
      expect(opened.mock.calls[opened.mock.calls.length - 1]?.[0]).toBeNull(),
    );
    expect(
      screen.getByRole("listbox").getAttribute("aria-activedescendant"),
    ).toBeNull();
    expect(marking).not.toHaveBeenCalled();
  });

  it("reads what it holds again rather than emptying it first", async () => {
    const { changed } = renderWithGeneration(6);
    await settled();

    changed(1);

    // The rows stay on screen while the answer is on its way: a list that blanks is a list that
    // flickers on every message that arrives.
    expect(screen.getByText("Subject 0")).toBeTruthy();
    await waitFor(() => expect(windowFor.mock.calls.length).toBeGreaterThan(1));
    expect(screen.getByText("Subject 0")).toBeTruthy();
  });
});

describe("MessageList, keys pressed on the buttons inside a row", () => {
  /** Enough rows that the row a key is pressed on is not the row the selection is on. */
  function aListOfTen() {
    windowFor.mockImplementation((request) =>
      Promise.resolve(page(request.offset, 10)),
    );
  }

  it("does not throw away the selected message when Delete is pressed on another row's button", async () => {
    // The list's key handler sits on the listbox, so a key pressed on a button inside any drawn
    // row bubbles up to it. Answering for them, Delete on the seventh row's read dot would throw
    // away whatever the selection was on — a different message, and into the bin, with nothing on
    // screen saying which one went.
    aListOfTen();
    renderList();
    await settled();

    const dots = screen.getAllByRole("button", { name: /mark as/i });
    expect(dots.length).toBeGreaterThan(1);

    fireEvent.keyDown(dots[1], { key: "Delete", bubbles: true });

    expect(deleting).not.toHaveBeenCalled();
  });

  it("does not re-open the selected message when Enter is pressed on another row's button", async () => {
    aListOfTen();
    const onOpen = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={onOpen}
        />
      </I18nProvider>,
    );
    await settled();
    onOpen.mockClear();

    const dots = screen.getAllByRole("button", { name: /mark as/i });
    fireEvent.keyDown(dots[1], { key: "Enter", bubbles: true });

    // The list answering Enter here cancelled the button's own activation and opened whatever the
    // selection was on instead — so the press did neither of the two things it could have meant.
    expect(onOpen).not.toHaveBeenCalled();
  });

  it("still throws away the selected message when Delete is pressed on the list itself", async () => {
    // The guard must not turn the list's own keys off. Without this, the fix above would read as
    // "Delete no longer deletes", which is the same test passing for the opposite reason.
    aListOfTen();
    renderList();
    await settled();

    const list = await chooseTheFirstRow();
    fireEvent.keyDown(list, { key: "Delete" });

    await waitFor(() => expect(deleting).toHaveBeenCalled());
  });
});

describe("MessageList, reaching a row's actions without a mouse", () => {
  function aListOfTen() {
    windowFor.mockImplementation((request) =>
      Promise.resolve(page(request.offset, 10)),
    );
  }

  it("keeps the buttons inside a row out of the tab order", async () => {
    // The list draws the visible band plus twelve rows either side, so these put twenty to forty
    // stops between the list and everything after it — and each one scrolled the list as it took
    // focus, so the wall regrew while somebody walked it. The Undo offer under the list expires
    // in eight seconds and was never reachable at all.
    aListOfTen();
    renderList();
    await settled();

    for (const dot of screen.getAllByRole("button", { name: /mark as/i })) {
      expect(dot.getAttribute("tabindex")).toBe("-1");
    }
  });

  it("marks the selected message read from the keyboard", async () => {
    // Taking the dot out of the tab order without this would make marking read a thing only a
    // mouse can do — and it is the state a person changes most often after opening a message.
    aListOfTen();
    renderList();
    await settled();

    // Chosen, and read by being chosen: the key then says otherwise.
    const list = await chooseTheFirstRow();
    await waitFor(() => expect(marking).toHaveBeenCalledWith("1", "1", true));
    marking.mockClear();
    fireEvent.keyDown(list, { key: "u" });

    await waitFor(() => expect(marking).toHaveBeenCalledWith("1", "1", false));

    // Held down, it says so once rather than read and unread for as long as it is held.
    marking.mockClear();
    fireEvent.keyDown(list, { key: "u", repeat: true });
    fireEvent.keyDown(list, { key: "u", repeat: true });
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(marking).not.toHaveBeenCalled();
  });

  it("marks it by the key in U's place on a keyboard of another script", async () => {
    aListOfTen();
    renderList();
    await settled();
    const list = await chooseTheFirstRow();
    await waitFor(() => expect(marking).toHaveBeenCalledWith("1", "1", true));
    marking.mockClear();

    fireEvent.keyDown(list, { key: "г", code: "KeyU" });
    await waitFor(() => expect(marking).toHaveBeenCalledWith("1", "1", false));
    fireEvent.keyDown(list, { key: "г", code: "KeyU", repeat: true });
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(marking).toHaveBeenCalledTimes(1);
  });
});

describe("MessageList, a stopped action in the tighter density", () => {
  /** A page whose first row carries an instruction that stopped. */
  function aStoppedRow() {
    windowFor.mockImplementation(async (request: { offset: number }) => {
      const window = page(request.offset, 3);
      const rows = [...window.rows];
      // A reason the catalogue actually has a sentence for. A made-up one would render as
      // nothing and the test would be asserting about a blank.
      if (rows[0]) rows[0] = { ...rows[0], stopped: "theServerRefused" };
      return { ...window, rows };
    });
  }

  function renderCompact() {
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          density="compact"
        />
      </I18nProvider>,
    );
  }

  it("says what stopped, in the tighter density as well as the roomy one", async () => {
    // The explanation and its button lived only in the roomy arm of the density branch, so
    // somebody reading a compact list watched an action fail with nothing said and no way to ask
    // again. The density a person chose is not a decision about whether they are told things.
    aStoppedRow();
    renderCompact();
    await settled();

    expect(await screen.findByText(/server would not do it/i)).toBeTruthy();
  });

  it("offers the way to ask again in the tighter density", async () => {
    aStoppedRow();
    renderCompact();
    await settled();

    fireEvent.click(await screen.findByRole("button", { name: /try again/i }));

    await waitFor(() => expect(asking).toHaveBeenCalled());
  });
});

describe("MessageList, saying whose mailbox a row is in", () => {
  /**
   * Three rows, the first two named by the address the core gives their mailboxes in a list of more
   * than one, and the third not, each with the preview given; the first stopped, where asked.
   */
  function named(preview: string | null = null, stopped = false) {
    windowFor.mockImplementation(async (request: { offset: number }) => {
      const window = page(request.offset, 3);
      return {
        ...window,
        rows: window.rows.map((row, at) => ({
          ...row,
          preview,
          stopped: stopped && at === 0 ? "theServerRefused" : null,
          ...(at === 2
            ? {}
            : { mailbox: at === 0 ? "zeta@example.com" : "kappa@example.net" }),
        })),
      };
    });
  }

  function renderIn(density: "comfortable" | "compact") {
    render(
      <I18nProvider initial="en">
        <MessageList scope={{ kind: "everything" }} density={density} />
      </I18nProvider>,
    );
  }

  /** The address a row shows for its mailbox: the one thing in a row it sets apart. */
  function addressIn(row: HTMLElement) {
    return row.querySelector("bdi");
  }

  /** The colour a line is drawn in, by the classes that give it one. */
  function colourOf(element: Element | null | undefined) {
    return Array.from(element?.classList ?? []).filter((name) =>
      /^text-[a-z]/.test(name),
    );
  }

  it("shows the address of each row's mailbox the core names, at the foot of the row", async () => {
    // The To line is whatever the sender wrote, so in a list of several mailboxes nothing else
    // on a row says which of them a message came to.
    named();
    renderIn("comfortable");
    await settled();

    const rows = screen.getAllByRole("option");
    expect(addressIn(rows[0])?.textContent).toBe("zeta@example.com");
    expect(addressIn(rows[1])?.textContent).toBe("kappa@example.net");
    expect(addressIn(rows[2])).toBeNull();
    expect(rows[2].textContent).not.toContain("Mailbox");
  });

  it("shows the address alone, cut short where the line is narrow, and says what it is to a screen reader", async () => {
    // A person knows their own addresses on sight; heard among the rest of the row, an address
    // alone could be the sender's, so the line naming it is said in its place, once.
    named();
    renderIn("comfortable");
    await settled();

    const row = screen.getAllByRole("option")[0];
    const address = addressIn(row);
    expect(address?.className).toContain("truncate");
    expect(address?.getAttribute("aria-hidden")).toBe("true");
    expect(address?.previousElementSibling?.className).toContain("sr-only");
    expect(
      screen.getAllByRole("option", {
        name: (spoken) =>
          spoken.includes("Mailbox: zeta@example.com") &&
          spoken.split("zeta@example.com").length === 2,
      }),
    ).toEqual([row]);
  });

  it("sets the address apart from the preview, at the end of the foot and not in its colour", async () => {
    // Where the preview starts its lines and in its colour, the address reads as one more line of
    // it, and the eye passes over it with the rest; under the date it reads as where the message
    // came, beside when.
    named("Here is the draft we talked about, with the figures");
    renderIn("comfortable");
    await settled();

    const row = screen.getAllByRole("option")[0];
    const line = addressIn(row)?.parentElement;
    const preview = screen.getAllByText(/Here is the draft/)[0];
    expect(line?.className).toContain("self-end");
    expect(colourOf(line)).not.toEqual([]);
    expect(colourOf(line)).not.toEqual(colourOf(preview));
  });

  it("shows it in the compact density beside the date, only where the row has room for it", async () => {
    // At the narrowest a compact row holds the sender, the subject and the date alone, and the
    // address would take the subject's place; the reading pane names the mailbox all the same.
    named();
    renderIn("compact");
    await settled();

    const row = screen.getAllByRole("option")[0];
    const line = addressIn(row)?.parentElement;
    expect(addressIn(row)?.textContent).toBe("zeta@example.com");
    expect(line?.className).toMatch(/(^| )hidden( |$)/);
    expect(line?.className).toContain("@xl:flex");
    expect(line?.closest(".\\@container")).not.toBeNull();
    expect(line?.nextElementSibling?.tagName).toBe("TIME");
    // Brighter than the date beside it, as the roomy row draws it.
    expect(colourOf(line)).not.toEqual(colourOf(line?.nextElementSibling));
  });

  it("gives the preview a line less for each line drawn under it", async () => {
    // Three lines of preview, what stopped, and the mailbox's line are more than a row holds, and
    // the lines that would be cut off are the ones at the foot of the row.
    named("Here is the draft we talked about, with the figures", true);
    renderIn("comfortable");
    await settled();

    const previews = screen.getAllByText(/Here is the draft/);
    // Stopped and named, named alone, and neither.
    expect(previews[0].className).toContain("line-clamp-1");
    expect(previews[1].className).toContain("line-clamp-2");
    expect(previews[2].className).toContain("line-clamp-3");
  });

  it("gives the preview a line less under an action that stopped, in a list of one mailbox", async () => {
    windowFor.mockImplementation(async (request: { offset: number }) => {
      const window = page(request.offset, 3);
      return {
        ...window,
        rows: window.rows.map((row, at) => ({
          ...row,
          preview: "Here is the draft we talked about, with the figures",
          stopped: at === 0 ? "theServerRefused" : null,
        })),
      };
    });
    renderList();
    await settled();

    const previews = screen.getAllByText(/Here is the draft/);
    expect(previews[0].className).toContain("line-clamp-2");
    expect(previews[1].className).toContain("line-clamp-3");
  });
});

describe("MessageList, saying where a row sits", () => {
  it("counts a row against the whole list, not against the page drawn", async () => {
    // The list draws about thirty rows out of however many there are, so a reader left to count
    // the ones in the page says "3 of 30" about a message three thousand rows down — a number
    // that is wrong and sounds authoritative.
    windowFor.mockImplementation((request) =>
      Promise.resolve(page(request.offset, 4000)),
    );

    renderList();
    await settled();

    const first = screen.getAllByRole("option")[0];
    expect(first.getAttribute("aria-posinset")).toBe("1");
    expect(first.getAttribute("aria-setsize")).toBe("4000");
  });
});

describe("following the message being read", () => {
  /** A row of a list of conversations, shown under its newest message. */
  function conversation(at: number, messageId: string, thread: string) {
    return {
      inConversation: 2,
      conversationId: thread,
      messageId,
      folderId: "1",
      stopped: null,
      subject: `Subject ${at}`,
      sender: `sender${at}@example.com`,
      preview: null,
      receivedAt: 1_700_000_000 - at * 60,
      unread: false,
      flagged: false,
      othersFlagged: false,
      leaving: false,
      arriving: false,
    };
  }

  function answering(rows: ReturnType<typeof conversation>[], epoch = "1") {
    windowFor.mockImplementation(async () => ({
      rows,
      total: rows.length,
      viewEpoch: epoch,
      notAnswering: [],
    }));
  }

  function renderEverything(returnTo?: {
    messageId: string;
    conversationId: string;
    at: number;
  }) {
    const onOpen = vi.fn();
    const draw = (generation: number) => (
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "everything" }}
          onOpen={onOpen}
          generation={generation}
          returnTo={returnTo && { ...returnTo, folderId: "1", top: 0 }}
        />
      </I18nProvider>
    );
    const view = render(draw(0));
    return {
      onOpen,
      again: (generation: number) => view.rerender(draw(generation)),
    };
  }

  it("keeps a conversation open in the reader when a reply arrives in it", async () => {
    // The row shows the newest message, and the reply is newer: the row now names another
    // message, and the one being read is still in the conversation it stands for.
    answering([conversation(0, "x", "t1"), conversation(1, "y", "t2")]);
    const { onOpen, again } = renderEverything();
    await settled();
    fireEvent.click(screen.getByText("Subject 0"));
    await waitFor(() =>
      expect(onOpen).toHaveBeenCalledWith({ messageId: "x", folderId: "1" }),
    );

    answering(
      [
        { ...conversation(0, "reply", "t1"), subject: "The reply" },
        conversation(1, "y", "t2"),
      ],
      "2",
    );
    again(1);
    await screen.findByText("The reply");
    await new Promise((resolve) => setTimeout(resolve, 50));

    expect(onOpen).not.toHaveBeenCalledWith(null);
    expect(
      screen.getByRole("listbox").getAttribute("aria-activedescendant"),
    ).toBe("message-list-row-0");
  });

  /** The reply case: `x` in the reader, and its conversation's row now showing an unread reply. */
  async function aReplyArrivedUnderTheOneBeingRead() {
    answering([conversation(0, "x", "t1"), conversation(1, "y", "t2")]);
    const { onOpen, again } = renderEverything();
    await settled();
    fireEvent.click(screen.getByText("Subject 0"));
    await waitFor(() =>
      expect(onOpen).toHaveBeenCalledWith({ messageId: "x", folderId: "1" }),
    );

    answering(
      [
        {
          ...conversation(0, "reply", "t1"),
          subject: "The reply",
          unread: true,
        },
        conversation(1, "y", "t2"),
      ],
      "2",
    );
    again(1);
    await screen.findByText("The reply");
    marking.mockClear();
    deleting.mockClear();
    return onOpen;
  }

  it("throws away and marks only the message being read, never another its row shows", async () => {
    // The row stands for the message in the reader and shows a reply nobody has seen. Acting on the
    // row, Delete would send that reply to the trash and `u` take its dot away unseen, while the
    // message being read stays where it is.
    await aReplyArrivedUnderTheOneBeingRead();
    const list = screen.getByRole("listbox");

    fireEvent.keyDown(list, { key: "Delete" });
    fireEvent.keyDown(list, { key: "u" });
    await new Promise((resolve) => setTimeout(resolve, 20));

    expect(deleting).not.toHaveBeenCalled();
    expect(marking).not.toHaveBeenCalled();
  });

  it("opens what a row shows when the row standing for another message is chosen again", async () => {
    // Chosen already, a click moves nothing, and a click that opened only what moved would leave
    // the reply the row shows impossible to open by clicking it.
    const onOpen = await aReplyArrivedUnderTheOneBeingRead();

    fireEvent.click(screen.getByText("The reply"));

    await waitFor(() =>
      expect(onOpen).toHaveBeenLastCalledWith({
        messageId: "reply",
        folderId: "1",
      }),
    );
    expect(marking).toHaveBeenCalledWith("reply", "1", true);
  });

  it("reads what a row shows when the row standing for another message is chosen by Enter", async () => {
    // Enter is a choice like a click. Opened straight from the key, the reply would stay unread:
    // its dot and the counts beside the folders would not move, nothing would say it had been
    // marked, and the mailbox would remember the message before it as the one left open.
    const onOpen = await aReplyArrivedUnderTheOneBeingRead();

    fireEvent.keyDown(screen.getByRole("listbox"), { key: "Enter" });

    await waitFor(() =>
      expect(onOpen).toHaveBeenLastCalledWith({
        messageId: "reply",
        folderId: "1",
      }),
    );
    expect(marking).toHaveBeenCalledWith("reply", "1", true);
  });

  it("lets go of a message its conversation no longer holds", async () => {
    // Its row stood for it while the conversation was closed. Opened, the conversation says what
    // it holds now, and a message that has left it -- archived, deleted, moved elsewhere -- is
    // not stood for any more. Not before the answer is in, though: a conversation still being
    // read says nothing about what it holds.
    answering([conversation(0, "x", "t1"), conversation(1, "y", "t2")]);
    let answer: (rows: ReturnType<typeof conversation>[]) => void = () => {};
    conversationFor.mockImplementation(
      () => new Promise((resolve) => (answer = resolve)),
    );
    const { onOpen } = renderEverything({
      messageId: "older",
      conversationId: "t1",
      at: 0,
    });
    await settled();
    await waitFor(() =>
      expect(
        screen.getByRole("listbox").getAttribute("aria-activedescendant"),
      ).toBe("message-list-row-0"),
    );

    fireEvent.keyDown(screen.getByRole("listbox"), { key: "ArrowRight" });
    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(onOpen).not.toHaveBeenCalledWith(null);

    await act(async () =>
      answer([{ ...conversation(0, "x", "t1"), inConversation: 1 }]),
    );

    await waitFor(() => expect(onOpen).toHaveBeenCalledWith(null));
  });

  it("comes back to a message read inside a conversation, on the conversation's row", async () => {
    answering([conversation(0, "x", "t1"), conversation(1, "y", "t2")]);
    const { onOpen } = renderEverything({
      messageId: "older",
      conversationId: "t1",
      at: 0,
    });
    await settled();

    await waitFor(() =>
      expect(
        screen.getByRole("listbox").getAttribute("aria-activedescendant"),
      ).toBe("message-list-row-0"),
    );
    expect(onOpen).not.toHaveBeenCalled();
  });

  /** A folder of `rows` messages, with the one being read at `at` when there is one. */
  function folderHolding(rows: number, kept: { at: number } | null) {
    windowFor.mockImplementation(async (request) => {
      const built = page(request.offset, rows);
      return {
        ...built,
        rows: built.rows.map((row, position) =>
          request.offset + position === kept?.at
            ? { ...row, messageId: "kept" }
            : row,
        ),
      };
    });
  }

  function renderReading(at: number, held?: number) {
    const onOpen = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          onOpen={onOpen}
          returnTo={{
            messageId: "kept",
            folderId: "1",
            conversationId: null,
            at,
            held,
            top: 0,
          }}
        />
      </I18nProvider>,
    );
    return onOpen;
  }

  it("finds a message that new mail pushed onto the next page rather than letting it go", async () => {
    // Left at row 99, the last of the first page; two messages arrived since, and it is at 101.
    folderHolding(250, { at: 101 });
    const onOpen = renderReading(99);
    await settled();

    await waitFor(() =>
      expect(
        screen.getByRole("listbox").getAttribute("aria-activedescendant"),
      ).toBe("message-list-row-101"),
    );
    expect(onOpen).not.toHaveBeenCalledWith(null);
  });

  it("finds a message more mail arrived above while the mailbox was left than a page holds", async () => {
    // Left at row 30 of fifty; two hundred arrived since, and it is at 230. Counted as though
    // nothing had arrived, only the pages within a page of row 30 would be read, it is on none of
    // them, and the reader would be closed on a message that is still there.
    folderHolding(250, { at: 230 });
    const onOpen = renderReading(30, 50);
    await settled();

    await waitFor(() =>
      expect(
        screen.getByRole("listbox").getAttribute("aria-activedescendant"),
      ).toBe("message-list-row-230"),
    );
    expect(onOpen).not.toHaveBeenCalledWith(null);
  });

  it("lets go of a message that is on none of the pages it could have moved to", async () => {
    folderHolding(250, null);
    const onOpen = renderReading(99);
    await settled();

    await waitFor(() => expect(onOpen).toHaveBeenCalledWith(null));
    const asked = windowFor.mock.calls.map(([request]) => request.offset);
    expect(asked).toContain(PAGE_SIZE);
  });
});

describe("going to the next unread message", () => {
  const FOLDER = { kind: "folder", folderId: "1" } as const;
  const CONVERSATIONS = { kind: "everything" } as const;
  const ADDING = systemHere() === "mac" ? { metaKey: true } : { ctrlKey: true };

  /** The core answering with this many rows, none of them unread but those named, some changed. */
  function answering(
    total: number,
    changed: Record<number, Partial<ListRowDto>> = {},
  ) {
    windowFor.mockImplementation(async (request) => {
      const built = page(request.offset, total);
      return {
        ...built,
        rows: built.rows.map((row, position) => ({
          ...row,
          unread: false,
          ...changed[request.offset + position],
        })),
      };
    });
  }

  /** A message of an open conversation, as the core reads it out. */
  function inside(messageId: string, subject: string, unread = false) {
    return { ...page(0, 1).rows[0], messageId, subject, unread };
  }

  /** The list, with a way to press a key in the window and to show another view. */
  function renderGoing(scope: ViewScopeDto = FOLDER) {
    const onOpen = vi.fn();
    let asked: Asked | null = null;
    let shown = scope;
    let filed: { messageId: string; state: "gone" } | null = null;
    let generation = 0;
    const drawn = () => (
      <I18nProvider initial="en">
        <MessageList
          scope={shown}
          onOpen={onOpen}
          asked={asked}
          filed={filed}
          generation={generation}
        />
      </I18nProvider>
    );
    const view = render(drawn());
    return {
      onOpen,
      press: (what: Asked["what"]) => {
        asked = { what };
        view.rerender(drawn());
      },
      again: () => {
        generation += 1;
        view.rerender(drawn());
      },
      show: (another: ViewScopeDto) => {
        shown = another;
        view.rerender(drawn());
      },
      /** The window says a message was filed away, before the core has let its row go. */
      fileAway: (messageId: string) => {
        filed = { messageId, state: "gone" };
        view.rerender(drawn());
      },
    };
  }

  const place = () =>
    screen.getByRole("listbox").getAttribute("aria-activedescendant");
  const aWhile = () => new Promise((resolve) => setTimeout(resolve, 30));

  it("opens the message the core names, on its row, and marks it read", async () => {
    answering(6, { 3: { unread: true } });
    const { onOpen, press } = renderGoing();
    await settled();
    fireEvent.click(screen.getByText("Subject 1"));
    unreadFor.mockResolvedValue({ row: 3, messageId: "4", conversationId: null });

    press("nextUnread");

    await waitFor(() =>
      expect(onOpen).toHaveBeenLastCalledWith({ messageId: "4", folderId: "1" }),
    );
    expect(place()).toBe("message-list-row-3");
    expect(marking).toHaveBeenLastCalledWith("4", "1", true);
    expect(unreadFor).toHaveBeenCalledTimes(1);
    expect(unreadFor).toHaveBeenCalledWith({
      scope: FOLDER,
      unreadOnly: false,
      keeping: null,
      from: { row: 1, reading: "2", inside: false },
      up: false,
    });
  });

  it("starts from what is on the screen where nothing is read: its top down, and its bottom up", async () => {
    answering(300);
    const { press } = renderGoing();
    await settled();

    press("nextUnread");
    await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(1));
    expect(unreadFor.mock.lastCall?.[0]).toMatchObject({
      from: { row: 0, reading: null, inside: false },
      up: false,
    });

    press("previousUnread");
    await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(2));
    const up = unreadFor.mock.lastCall?.[0];
    expect(up).toMatchObject({ from: { reading: null, inside: false }, up: true });
    expect(up?.from.row).toBeGreaterThan(2);
    expect(up?.from.row).toBeLessThan(20);
  });

  it("goes to one far past the rows the list holds", async () => {
    answering(5_000, { 4_230: { unread: true } });
    const { onOpen, press } = renderGoing();
    await settled();
    unreadFor.mockResolvedValue({
      row: 4_230,
      messageId: "4231",
      conversationId: null,
    });

    press("nextUnread");

    await waitFor(() =>
      expect(onOpen).toHaveBeenLastCalledWith({
        messageId: "4231",
        folderId: "1",
      }),
    );
    expect(place()).toBe("message-list-row-4230");
  });

  it("goes to it where it is by then, when mail moved it since the core looked", async () => {
    answering(300, { 104: { messageId: "found", unread: true } });
    const { onOpen, press } = renderGoing();
    await settled();
    unreadFor.mockResolvedValue({
      row: 101,
      messageId: "found",
      conversationId: null,
    });

    press("nextUnread");

    await waitFor(() =>
      expect(onOpen).toHaveBeenLastCalledWith({
        messageId: "found",
        folderId: "1",
      }),
    );
    expect(place()).toBe("message-list-row-104");
  });

  it("reads again a page held from before the message came", async () => {
    answering(6);
    const { onOpen, press } = renderGoing();
    await settled();
    answering(7, { 2: { messageId: "new", subject: "New one", unread: true } });
    unreadFor.mockResolvedValue({ row: 2, messageId: "new", conversationId: null });

    press("nextUnread");

    await waitFor(() =>
      expect(onOpen).toHaveBeenLastCalledWith({ messageId: "new", folderId: "1" }),
    );
    expect(place()).toBe("message-list-row-2");
  });

  it("opens the conversation the message is inside, and goes to it there", async () => {
    answering(4, { 2: { inConversation: 3, conversationId: "t" } });
    conversationFor.mockResolvedValue([
      inside("oldest", "Oldest"),
      inside("middle", "Middle", true),
      inside("3", "Subject 2"),
    ]);
    const { onOpen, press } = renderGoing(CONVERSATIONS);
    await settled();
    unreadFor.mockResolvedValue({
      row: 2,
      messageId: "middle",
      conversationId: "t",
    });

    press("nextUnread");

    await waitFor(() =>
      expect(onOpen).toHaveBeenLastCalledWith({
        messageId: "middle",
        folderId: "1",
      }),
    );
    expect(screen.getByText("Oldest")).not.toBeNull();
    expect(conversationFor).toHaveBeenCalledTimes(1);
    expect(conversationFor).toHaveBeenCalledWith("3");
    expect(marking).toHaveBeenLastCalledWith("middle", "1", true);

    // From there on, it is inside the conversation that the next one is looked for from.
    unreadFor.mockResolvedValue(null);
    press("nextUnread");
    await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(2));
    expect(unreadFor.mock.lastCall?.[0].from).toEqual({
      row: 2,
      reading: "middle",
      inside: true,
    });
  });

  it("goes on inside a conversation that is open without reading it again", async () => {
    answering(4, { 2: { inConversation: 3, conversationId: "t" } });
    conversationFor.mockResolvedValue([
      inside("oldest", "Oldest"),
      inside("middle", "Middle", true),
      inside("3", "Subject 2"),
    ]);
    const { onOpen, press } = renderGoing(CONVERSATIONS);
    await settled();
    fireEvent.click(screen.getByLabelText("3 messages in this conversation"));
    await screen.findByText("Oldest");
    unreadFor.mockResolvedValue({
      row: 2,
      messageId: "middle",
      conversationId: "t",
    });

    press("nextUnread");

    await waitFor(() =>
      expect(onOpen).toHaveBeenLastCalledWith({
        messageId: "middle",
        folderId: "1",
      }),
    );
    expect(screen.getByText("Oldest")).not.toBeNull();
    expect(conversationFor).toHaveBeenCalledTimes(1);
  });

  it("reads an open conversation again where the message came after it was opened", async () => {
    answering(4, { 2: { inConversation: 2, conversationId: "t" } });
    conversationFor.mockResolvedValue([
      inside("oldest", "Oldest"),
      inside("3", "Subject 2"),
    ]);
    const { onOpen, press } = renderGoing(CONVERSATIONS);
    await settled();
    fireEvent.click(screen.getByLabelText("2 messages in this conversation"));
    await screen.findByText("Oldest");
    conversationFor.mockResolvedValue([
      inside("oldest", "Oldest"),
      inside("late", "Came late", true),
      inside("3", "Subject 2"),
    ]);
    unreadFor.mockResolvedValue({
      row: 2,
      messageId: "late",
      conversationId: "t",
    });

    press("nextUnread");

    await waitFor(() =>
      expect(onOpen).toHaveBeenLastCalledWith({ messageId: "late", folderId: "1" }),
    );
    expect(conversationFor).toHaveBeenCalledTimes(2);
  });

  it("stays where it is where there is none that way", async () => {
    answering(6);
    const { onOpen, press } = renderGoing();
    await settled();
    fireEvent.click(screen.getByText("Subject 2"));
    await waitFor(() => expect(onOpen).toHaveBeenCalledTimes(1));

    press("previousUnread");
    await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(1));
    await act(aWhile);

    expect(unreadFor.mock.lastCall?.[0].up).toBe(true);
    expect(onOpen).toHaveBeenCalledTimes(1);
    expect(place()).toBe("message-list-row-2");
  });

  it("stays where it is when the core cannot look, or cannot show what it found", async () => {
    answering(300);
    const { onOpen, press } = renderGoing();
    await settled();
    fireEvent.click(screen.getByText("Subject 2"));
    await waitFor(() => expect(onOpen).toHaveBeenCalledTimes(1));
    const refused = { code: "storageUnavailable", message: "", path: null };

    unreadFor.mockRejectedValue(refused);
    press("nextUnread");
    await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(1));
    await act(aWhile);
    expect(place()).toBe("message-list-row-2");

    // Found on a page that is then not read: nothing is gone to that nobody can see.
    unreadFor.mockResolvedValue({ row: 250, messageId: "251", conversationId: null });
    windowFor.mockRejectedValue(refused);
    press("nextUnread");
    await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(2));
    await act(aWhile);
    expect(onOpen).toHaveBeenCalledTimes(1);
  });

  it("goes where the last press asked, whichever answer comes first", async () => {
    answering(6, { 1: { unread: true }, 4: { unread: true } });
    const { onOpen, press } = renderGoing();
    await settled();
    fireEvent.click(screen.getByText("Subject 2"));
    await waitFor(() => expect(onOpen).toHaveBeenCalledTimes(1));
    const answers: ((next: NextUnreadDto | null) => void)[] = [];
    unreadFor.mockImplementation(
      () => new Promise((resolve) => answers.push(resolve)),
    );

    press("nextUnread");
    press("previousUnread");
    await waitFor(() => expect(answers).toHaveLength(2));
    await act(async () => {
      answers[1]({ row: 1, messageId: "2", conversationId: null });
      answers[0]({ row: 4, messageId: "5", conversationId: null });
      await aWhile();
    });

    expect(onOpen).toHaveBeenCalledTimes(2);
    expect(onOpen).toHaveBeenLastCalledWith({ messageId: "2", folderId: "1" });
    expect(place()).toBe("message-list-row-1");
  });

  it("leaves a person where they went while the core was looking", async () => {
    answering(6, { 4: { unread: true } });
    const { onOpen, press } = renderGoing();
    await settled();
    let answer: (next: NextUnreadDto | null) => void = () => {};
    unreadFor.mockImplementation(
      () => new Promise((resolve) => (answer = resolve)),
    );

    press("nextUnread");
    await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(1));
    fireEvent.click(screen.getByText("Subject 1"));
    await act(async () => {
      answer({ row: 4, messageId: "5", conversationId: null });
      await aWhile();
    });

    expect(place()).toBe("message-list-row-1");
    expect(onOpen).toHaveBeenCalledTimes(1);
    expect(onOpen).toHaveBeenCalledWith({ messageId: "2", folderId: "1" });
  });

  it("leaves a person where they went before what it found was drawn", async () => {
    answering(6, { 4: { unread: true } });
    const { onOpen, press } = renderGoing();
    await settled();
    let answer: (next: NextUnreadDto | null) => void = () => {};
    unreadFor.mockImplementation(
      () => new Promise((resolve) => (answer = resolve)),
    );

    press("nextUnread");
    await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(1));
    // Nothing is drawn until this ends, so the click falls between finding it and going to it.
    await act(async () => {
      answer({ row: 4, messageId: "5", conversationId: null });
      await aWhile();
      fireEvent.click(screen.getByText("Subject 1"));
    });

    expect(place()).toBe("message-list-row-1");
    expect(onOpen).toHaveBeenCalledTimes(1);
    expect(onOpen).toHaveBeenCalledWith({ messageId: "2", folderId: "1" });
  });

  it("opens no conversation once a person has gone elsewhere while the core was looking", async () => {
    answering(4, { 2: { inConversation: 3, conversationId: "t" } });
    const { onOpen, press } = renderGoing(CONVERSATIONS);
    await settled();
    let answer: (next: NextUnreadDto | null) => void = () => {};
    unreadFor.mockImplementation(
      () => new Promise((resolve) => (answer = resolve)),
    );

    press("nextUnread");
    await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(1));
    fireEvent.click(screen.getByText("Subject 1"));
    await act(async () => {
      answer({ row: 2, messageId: "middle", conversationId: "t" });
      await aWhile();
    });

    expect(conversationFor).not.toHaveBeenCalled();
    expect(onOpen).toHaveBeenCalledTimes(1);
  });

  it("goes nowhere in another view than the one it was pressed in", async () => {
    answering(6, { 4: { unread: true } });
    const { onOpen, press, show } = renderGoing();
    await settled();
    let answer: (next: NextUnreadDto | null) => void = () => {};
    unreadFor.mockImplementation(
      () => new Promise((resolve) => (answer = resolve)),
    );

    press("nextUnread");
    await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(1));
    show({ kind: "folder", folderId: "4" });
    await settled();
    await act(async () => {
      answer({ row: 4, messageId: "5", conversationId: null });
      await aWhile();
    });

    expect(onOpen).not.toHaveBeenCalledWith({ messageId: "5", folderId: "1" });
    expect(unreadFor).toHaveBeenCalledTimes(1);
  });

  it("reads no page of the view a person has left", async () => {
    answering(300);
    const { press, show } = renderGoing();
    await settled();
    let answer: (next: NextUnreadDto | null) => void = () => {};
    unreadFor.mockImplementation(
      () => new Promise((resolve) => (answer = resolve)),
    );

    press("nextUnread");
    await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(1));
    show({ kind: "folder", folderId: "4" });
    await settled();
    windowFor.mockClear();
    await act(async () => {
      answer({ row: 250, messageId: "251", conversationId: null });
      await aWhile();
    });

    expect(windowFor).not.toHaveBeenCalled();
  });

  it("waits for a page the press before it asked for, and asks for it no second time", async () => {
    let arrive: () => void = () => {};
    windowFor.mockImplementation(async (request) => {
      if (request.offset === 200)
        await new Promise<void>((resolve) => (arrive = resolve));
      return page(request.offset, 300);
    });
    const { onOpen, press } = renderGoing();
    await settled();
    unreadFor.mockResolvedValue({ row: 250, messageId: "251", conversationId: null });
    const askedForIt = () =>
      windowFor.mock.calls.filter(([request]) => request.offset === 200);

    press("nextUnread");
    await waitFor(() => expect(askedForIt()).toHaveLength(1));
    press("nextUnread");
    await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(2));
    await act(aWhile);
    expect(onOpen).not.toHaveBeenCalled();
    await act(async () => {
      arrive();
      await aWhile();
    });

    expect(onOpen).toHaveBeenLastCalledWith({ messageId: "251", folderId: "1" });
    expect(askedForIt()).toHaveLength(1);
  });

  it("starts from where the message being read was last seen while no page read again holds it", async () => {
    answering(300);
    const { onOpen, press, again } = renderGoing();
    await settled();
    fireEvent.click(screen.getByText("Subject 1"));
    await waitFor(() => expect(onOpen).toHaveBeenCalledTimes(1));
    // It moved onto the next page, which is still on its way.
    windowFor.mockImplementation((request) => {
      if (request.offset > 0) return new Promise(() => {});
      const first = page(0, 300);
      const rows = first.rows.map((row, at) =>
        at === 1 ? { ...row, messageId: "new", subject: "New one" } : row,
      );
      return Promise.resolve({ ...first, rows });
    });
    again();
    await screen.findByText("New one");

    press("nextUnread");

    await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(1));
    expect(unreadFor.mock.lastCall?.[0].from).toEqual({
      row: 1,
      reading: "2",
      inside: false,
    });
  });

  it("asks nothing in a list with no mail in it", async () => {
    answering(0);
    const { press } = renderGoing();
    await waitFor(() => expect(windowFor).toHaveBeenCalled());
    await act(aWhile);

    press("nextUnread");
    press("previousUnread");
    await act(aWhile);

    expect(unreadFor).not.toHaveBeenCalled();
  });

  it("answers each press once, and none that is another's or was made before it was drawn", async () => {
    answering(6);
    const { press, again } = renderGoing();
    await settled();

    for (const other of ["flag", "junk", "archive", "moveTo", "answer"] as const)
      press(other);
    await act(aWhile);
    expect(unreadFor).not.toHaveBeenCalled();

    press("nextUnread");
    await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(1));
    again();
    await act(aWhile);
    expect(unreadFor).toHaveBeenCalledTimes(1);

    cleanup();
    render(
      <I18nProvider initial="en">
        <MessageList scope={FOLDER} asked={{ what: "nextUnread" }} />
      </I18nProvider>,
    );
    await settled();
    await act(aWhile);
    expect(unreadFor).toHaveBeenCalledTimes(1);
  });

  it("starts from the list's place while several are selected, and reads the one it finds", async () => {
    answering(6, { 5: { unread: true } });
    const { onOpen, press } = renderGoing();
    await settled();
    fireEvent.click(screen.getByText("Subject 1"));
    fireEvent.click(screen.getByText("Subject 3"), ADDING);
    await waitFor(() => expect(onOpen).toHaveBeenLastCalledWith(null));
    unreadFor.mockResolvedValue({ row: 5, messageId: "6", conversationId: null });

    press("nextUnread");

    await waitFor(() =>
      expect(onOpen).toHaveBeenLastCalledWith({ messageId: "6", folderId: "1" }),
    );
    expect(unreadFor.mock.lastCall?.[0].from).toEqual({
      row: 3,
      reading: null,
      inside: false,
    });
  });

  it("says where it stands by the core's count, past a row filed away that the core still holds", async () => {
    answering(6);
    const { press, fileAway } = renderGoing();
    await settled();
    fileAway("1");
    await waitFor(() => expect(screen.queryByText("Subject 0")).toBeNull());
    fireEvent.click(screen.getByText("Subject 3"));

    press("nextUnread");

    await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(1));
    expect(unreadFor.mock.lastCall?.[0].from).toMatchObject({
      row: 3,
      reading: "4",
    });
  });

  it("goes from the menu bar as by the keys, down the list and up it", async () => {
    answering(6, { 4: { unread: true } });
    const { onOpen } = renderGoing();
    await settled();
    fireEvent.click(screen.getByText("Subject 2"));
    unreadFor.mockResolvedValue({ row: 4, messageId: "5", conversationId: null });

    act(() => chooseInTheMenu({ item: "nextUnread" }));
    await waitFor(() =>
      expect(onOpen).toHaveBeenLastCalledWith({ messageId: "5", folderId: "1" }),
    );
    expect(unreadFor.mock.lastCall?.[0].up).toBe(false);

    act(() => chooseInTheMenu({ item: "previousUnread" }));
    await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(2));
    expect(unreadFor.mock.lastCall?.[0]).toMatchObject({
      from: { row: 4, reading: "5" },
      up: true,
    });
  });
});

describe("the place a list is scrolled back to", () => {
  // How far the list could scroll, which this environment reports as nothing: every place asked
  // for would come back as the top.
  beforeAll(() => {
    Object.defineProperty(HTMLElement.prototype, "scrollHeight", {
      configurable: true,
      get() {
        return 100_000;
      },
    });
  });
  afterAll(() => {
    delete (HTMLElement.prototype as { scrollHeight?: number }).scrollHeight;
  });

  function renderAt(top: number) {
    windowFor.mockImplementation(async (request) => page(request.offset, 300));
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          returnTo={{
            messageId: null,
            folderId: null,
            conversationId: null,
            at: null,
            top,
          }}
        />
      </I18nProvider>,
    );
  }

  it("leaves a list left at its top where it starts, gutter and all", async () => {
    const scrolled = vi.spyOn(HTMLElement.prototype, "scrollTo");
    renderAt(0);
    await settled();

    const tops = scrolled.mock.calls.map(
      ([to]) => (to as ScrollToOptions | undefined)?.top,
    );
    scrolled.mockRestore();
    expect(tops).not.toContain(LIST_GUTTER);
  });

  it("puts the row left at the top back there with the gutter above it", async () => {
    const scrolled = vi.spyOn(HTMLElement.prototype, "scrollTo");
    renderAt(5);
    await settled();

    const tops = scrolled.mock.calls.map(
      ([to]) => (to as ScrollToOptions | undefined)?.top,
    );
    scrolled.mockRestore();
    expect(tops).toContain(5 * ROW_HEIGHT.comfortable);
  });
});

describe("a dot the person took away", () => {
  it("stays away through an answer the core gave before it wrote the change down", async () => {
    // A pass announcing its own change re-reads the list while the write is still on its way. That
    // answer says the message is unread, and laid over the rows as it came it puts the dot back
    // under a message just opened.
    let written: () => void = () => {};
    marking.mockImplementation(
      () => new Promise<number>((resolve) => (written = () => resolve(1))),
    );
    // Each answer names itself on its second row, so the test knows it has landed.
    const answeringAs = (said: string) =>
      windowFor.mockImplementation(async (request) => {
        const built = page(request.offset, 6);
        return {
          ...built,
          rows: built.rows.map((row, at) =>
            at === 1 ? { ...row, subject: said } : row,
          ),
        };
      });
    answeringAs("First answer");
    const draw = (generation: number) => (
      <I18nProvider initial="en">
        <MessageList
          scope={{ kind: "folder", folderId: "1" }}
          generation={generation}
        />
      </I18nProvider>
    );
    const view = render(draw(0));
    await settled();
    const dots = () =>
      screen.queryAllByRole("button", { name: "Mark as read" }).length;
    expect(dots()).toBe(2);

    fireEvent.click(screen.getByText("Subject 5"));
    await waitFor(() => expect(dots()).toBe(1));

    answeringAs("Asked before the write");
    view.rerender(draw(1));
    await screen.findByText("Asked before the write");
    expect(dots()).toBe(1);

    // Written down: what the core says from now on is its word, taken as it is — an undo, say.
    written();
    await new Promise((resolve) => setTimeout(resolve, 0));
    answeringAs("Asked after the write");
    view.rerender(draw(2));
    await screen.findByText("Asked after the write");
    expect(dots()).toBe(2);
  });
});

describe("selecting several messages", () => {
  /** What a click adds a row with on the system the tests run on: Cmd on macOS, Ctrl elsewhere. */
  const ADDING = systemHere() === "mac" ? { metaKey: true } : { ctrlKey: true };

  type Told = {
    messageId: string;
    state: "gone" | "back";
    folderId?: string;
    others?: { messageId: string; folderId: string }[];
  };

  /** A list telling everything it is asked to tell, with a way to say a press was filed. */
  function renderSeveral(rows = 6) {
    windowFor.mockImplementation(async (request) => page(request.offset, rows));
    const opened = vi.fn();
    const chose = vi.fn();
    const filedOut = vi.fn();
    const counted = vi.fn();
    let filed: Told | null = null;
    let scope:
      | { kind: "folder"; folderId: string }
      | {
          kind: "looking";
          typed: string;
        } = { kind: "folder", folderId: "1" };
    let generation = 0;

    const drawn = () => (
      <I18nProvider initial="en">
        <MessageList
          scope={scope}
          onOpen={opened}
          onChoose={chose}
          onFiled={filedOut}
          onMarking={counted}
          filed={filed}
          generation={generation}
        />
      </I18nProvider>
    );
    const view = render(drawn());

    return {
      opened,
      chose,
      filedOut,
      counted,
      view,
      tell: (told: Told) => {
        filed = told;
        view.rerender(drawn());
      },
      lookFor: (typed: string) => {
        scope = { kind: "looking", typed };
        view.rerender(drawn());
      },
      passed: () => {
        generation += 1;
        view.rerender(drawn());
      },
    };
  }

  /** What the list last told about the messages selected together. */
  function choiceOf(chose: ReturnType<typeof vi.fn>): Choice | null {
    const calls = chose.mock.calls;
    return (calls[calls.length - 1]?.[0] as Choice | null) ?? null;
  }

  function ids(choice: Choice | null) {
    return choice?.chosen.map((one) => one.messageId) ?? [];
  }

  function click(
    index: number,
    held: Partial<
      Record<"metaKey" | "ctrlKey" | "shiftKey" | "altKey", boolean>
    > = {},
  ) {
    fireEvent.click(screen.getByText(`Subject ${index}`), held);
  }

  function selected(index: number) {
    return document
      .getElementById(`message-list-row-${index}`)
      ?.getAttribute("aria-selected");
  }

  it("selects a second message beside the one being read, and reads neither", async () => {
    const { opened, chose } = renderSeveral();
    await settled();

    click(1);
    opened.mockClear();
    marking.mockClear();
    click(3, ADDING);

    // Rows are numbered from one, so "Subject 1" is the message with identifier "2".
    expect(ids(choiceOf(chose))).toEqual(["2", "4"]);
    expect(choiceOf(chose)?.chosen[0]).toEqual({
      messageId: "2",
      folderId: "1",
      unread: false,
      flagged: false,
    });
    expect(opened).toHaveBeenLastCalledWith(null);
    expect(marking).not.toHaveBeenCalled();
    expect([selected(1), selected(2), selected(3)]).toEqual([
      "true",
      "false",
      "true",
    ]);
    expect(
      screen.getByRole("listbox").getAttribute("aria-multiselectable"),
    ).toBe("true");
  });

  it("adds nothing to a list where nothing is being read: the row clicked is read", async () => {
    const { opened, chose } = renderSeveral();
    await settled();

    click(2, ADDING);

    expect(choiceOf(chose)).toBeNull();
    expect(opened).toHaveBeenLastCalledWith({ messageId: "3", folderId: "1" });
  });

  it("selects every row from the one being read to the one clicked with Shift, either way", async () => {
    const { chose } = renderSeveral();
    await settled();

    click(1);
    click(4, { shiftKey: true });
    expect(ids(choiceOf(chose))).toEqual(["2", "3", "4", "5"]);

    click(4);
    click(1, { shiftKey: true });
    expect(ids(choiceOf(chose))).toEqual(["2", "3", "4", "5"]);
  });

  it("stretches the selection with Shift and an arrow, and reads the first message again once back on it", async () => {
    const { opened, chose } = renderSeveral();
    await settled();
    const list = screen.getByRole("listbox");

    click(2);
    fireEvent.keyDown(list, { key: "ArrowDown", shiftKey: true });
    fireEvent.keyDown(list, { key: "ArrowDown", shiftKey: true });
    expect(ids(choiceOf(chose))).toEqual(["3", "4", "5"]);
    expect(list.getAttribute("aria-activedescendant")).toBe(
      "message-list-row-4",
    );

    fireEvent.keyDown(list, { key: "ArrowUp", shiftKey: true });
    expect(ids(choiceOf(chose))).toEqual(["3", "4"]);
    fireEvent.keyDown(list, { key: "ArrowUp", shiftKey: true });

    expect(choiceOf(chose)).toBeNull();
    await waitFor(() =>
      expect(opened).toHaveBeenLastCalledWith({
        messageId: "3",
        folderId: "1",
      }),
    );
  });

  it("takes a message out with a second click, and reads the one left", async () => {
    const { opened, chose } = renderSeveral();
    await settled();

    click(1);
    click(3, ADDING);
    click(4, ADDING);
    click(3, ADDING);
    expect(ids(choiceOf(chose))).toEqual(["2", "5"]);

    click(4, ADDING);
    expect(choiceOf(chose)).toBeNull();
    await waitFor(() =>
      expect(opened).toHaveBeenLastCalledWith({
        messageId: "2",
        folderId: "1",
      }),
    );
  });

  it("goes back to one message read on a plain click", async () => {
    const { opened, chose } = renderSeveral();
    await settled();

    click(1);
    click(3, ADDING);
    click(4);

    expect(choiceOf(chose)).toBeNull();
    await waitFor(() =>
      expect(opened).toHaveBeenLastCalledWith({
        messageId: "5",
        folderId: "1",
      }),
    );
    expect([selected(1), selected(3), selected(4)]).toEqual([
      "false",
      "false",
      "true",
    ]);
  });

  it("throws every selected message away with Delete, as one press", async () => {
    const { chose, filedOut } = renderSeveral();
    await settled();

    click(1);
    click(3, ADDING);
    fireEvent.keyDown(screen.getByRole("listbox"), { key: "Delete" });

    await waitFor(() =>
      expect(filedOut).toHaveBeenCalledWith({
        messageId: "2",
        folderId: "1",
        what: "deleted",
        others: [{ messageId: "4", folderId: "1" }],
      }),
    );
    expect(deletingMany).toHaveBeenCalledTimes(1);
    expect(deletingMany).toHaveBeenCalledWith([
      { messageId: "2", folderId: "1" },
      { messageId: "4", folderId: "1" },
    ]);
    expect(deleting).not.toHaveBeenCalled();
    expect(choiceOf(chose)).not.toBeNull();
  });

  it("asks once however often a press is repeated while the first is on its way", async () => {
    let answer: () => void = () => {};
    deletingMany.mockImplementation(
      (chosen) =>
        new Promise<ChosenDto[]>((done) => (answer = () => done(chosen))),
    );
    const { filedOut } = renderSeveral();
    await settled();
    const list = screen.getByRole("listbox");

    click(1);
    click(3, ADDING);
    fireEvent.keyDown(list, { key: "Delete" });
    fireEvent.keyDown(list, { key: "Backspace" });
    await waitFor(() => expect(deletingMany).toHaveBeenCalled());
    fireEvent.keyDown(list, { key: "Delete" });
    await act(async () => answer());

    expect(deletingMany).toHaveBeenCalledTimes(1);
    expect(filedOut).toHaveBeenCalledTimes(1);
  });

  it("files nothing and tells nothing when the core refuses the press", async () => {
    archivingMany.mockRejectedValue({
      code: "folderCannotReceive",
      message: "",
      path: null,
    });
    const { chose, filedOut } = renderSeveral();
    await settled();

    click(1);
    click(3, ADDING);
    await expect(
      choiceOf(chose)?.act({ what: "archive" }),
    ).rejects.toMatchObject({ code: "folderCannotReceive" });

    expect(filedOut).not.toHaveBeenCalled();
    expect(ids(choiceOf(chose))).toEqual(["2", "4"]);
  });

  it("marks every selected message read with u while any is unread, and unread once none is", async () => {
    // Of the rows drawn, every fifth is unread: "Subject 5" is, "Subject 4" is not.
    const { chose, counted } = renderSeveral(8);
    await settled();
    const list = screen.getByRole("listbox");

    click(4);
    click(5, ADDING);
    expect(choiceOf(chose)?.unread).toBe(true);
    fireEvent.keyDown(list, { key: "u" });

    // Only the message it changes is asked for, and counted: the other was read already.
    await waitFor(() =>
      expect(markingMany).toHaveBeenLastCalledWith(
        [{ messageId: "6", folderId: "1" }],
        true,
      ),
    );
    expect(counted).toHaveBeenCalledTimes(1);
    expect(counted.mock.calls[0]?.slice(0, 2)).toEqual(["1", true]);
    expect(counted.mock.calls[0]?.[3]).toBe(1);
    await waitFor(() => expect(choiceOf(chose)?.unread).toBe(false));

    fireEvent.keyDown(list, { key: "u" });
    await waitFor(() =>
      expect(markingMany).toHaveBeenLastCalledWith(
        [
          { messageId: "5", folderId: "1" },
          { messageId: "6", folderId: "1" },
        ],
        false,
      ),
    );
    // One change to the counts of the folder, of two.
    expect(counted).toHaveBeenCalledTimes(2);
    expect(counted.mock.calls[1]?.[3]).toBe(2);
    await waitFor(() => expect(choiceOf(chose)?.unread).toBe(true));

    // And once for a key held down.
    markingMany.mockClear();
    fireEvent.keyDown(list, { key: "u", repeat: true });
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));
    expect(markingMany).not.toHaveBeenCalled();

    // By the key in U's place on a Russian keyboard as well.
    fireEvent.keyDown(list, { key: "г", code: "KeyU" });
    await waitFor(() => expect(markingMany).toHaveBeenCalledTimes(1));
  });

  it("puts every dot back when marking them could not be written down", async () => {
    markingMany.mockRejectedValue({
      code: "storageUnavailable",
      message: "",
      path: null,
    });
    const { chose } = renderSeveral(8);
    await settled();

    click(4);
    click(5, ADDING);
    fireEvent.keyDown(screen.getByRole("listbox"), { key: "u" });

    await waitFor(() => expect(markingMany).toHaveBeenCalled());
    await waitFor(() => expect(choiceOf(chose)?.unread).toBe(true));
  });

  it("does what the menu of a selected row offers to all of them, and only that row's otherwise", async () => {
    const { filedOut } = renderSeveral();
    await settled();

    click(1);
    click(3, ADDING);
    fireEvent.contextMenu(screen.getByText("Subject 3"));
    expect(
      await screen.findByRole("menu", {
        name: "Actions for the selected messages",
      }),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("menuitem", { name: "Archive" }));

    await waitFor(() =>
      expect(archivingMany).toHaveBeenCalledWith([
        { messageId: "2", folderId: "1" },
        { messageId: "4", folderId: "1" },
      ]),
    );
    await waitFor(() =>
      expect(filedOut).toHaveBeenCalledWith(
        expect.objectContaining({ what: "archived", messageId: "2" }),
      ),
    );

    archiving.mockResolvedValue(true);
    fireEvent.contextMenu(screen.getByText("Subject 5"));
    expect(
      await screen.findByRole("menu", { name: "Actions for this message" }),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("menuitem", { name: "Archive" }));
    await waitFor(() => expect(archiving).toHaveBeenCalledWith("6", "1"));
    expect(archivingMany).toHaveBeenCalledTimes(1);
  });

  it("plays a press out of the list together, and reads the message after it", async () => {
    const { opened, chose, tell } = renderSeveral();
    await settled();

    click(1);
    click(2, { shiftKey: true });
    tell({
      messageId: "2",
      state: "gone",
      folderId: "1",
      others: [{ messageId: "3", folderId: "1" }],
    });

    expect(choiceOf(chose)).toBeNull();
    await waitFor(() =>
      expect(opened).toHaveBeenLastCalledWith({
        messageId: "4",
        folderId: "1",
      }),
    );
    await waitFor(() => {
      expect(screen.queryByText("Subject 1")).toBeNull();
      expect(screen.queryByText("Subject 2")).toBeNull();
    });
    expect(selected(1)).toBe("true");
    expect(screen.getByText("Subject 3")).toBeTruthy();
  });

  it("brings a press back whole when the way back is taken while it is still sliding", async () => {
    const { tell } = renderSeveral();
    await settled();

    click(1);
    click(3, ADDING);
    tell({
      messageId: "2",
      state: "gone",
      folderId: "1",
      others: [{ messageId: "4", folderId: "1" }],
    });
    tell({
      messageId: "2",
      state: "back",
      others: [{ messageId: "4", folderId: "1" }],
    });
    await act(() => new Promise((done) => setTimeout(done, LEAVING_MS * 2)));

    expect(screen.getByText("Subject 1")).toBeTruthy();
    expect(screen.getByText("Subject 3")).toBeTruthy();
  });

  it("takes a stretch made while rows are read again between the two messages it was made between", async () => {
    // A message arriving between the two ends while the rows are on their way is among them: what
    // is selected is every message from the one to the other, wherever they stand once read.
    let answer: (window: ViewWindowDto) => void = () => {};
    const { chose, passed } = renderSeveral();
    await settled();

    click(1);
    windowFor.mockImplementation(
      () => new Promise<ViewWindowDto>((done) => (answer = done)),
    );
    passed();
    click(4, { shiftKey: true });
    expect(ids(choiceOf(chose))).toEqual(["2", "3", "4", "5"]);

    const before = page(0, 6);
    const arrived = {
      ...before.rows[3]!,
      messageId: "new",
      subject: "Arrived",
    };
    await act(async () =>
      answer({
        ...before,
        total: 7,
        viewEpoch: "2",
        rows: [...before.rows.slice(0, 3), arrived, ...before.rows.slice(3)],
      }),
    );

    await waitFor(() =>
      expect(ids(choiceOf(chose))).toEqual(["2", "3", "new", "4", "5"]),
    );
  });

  it("lets the selection go when the words being looked for change", async () => {
    const { chose, lookFor } = renderSeveral();
    await settled();

    click(1);
    click(3, ADDING);
    expect(choiceOf(chose)).not.toBeNull();
    lookFor("subject");

    expect(choiceOf(chose)).toBeNull();
  });

  it("tells the reading pane nothing is selected once the list itself goes", async () => {
    const { chose, view } = renderSeveral();
    await settled();

    click(1);
    click(3, ADDING);
    view.unmount();

    expect(choiceOf(chose)).toBeNull();
  });

  describe("where a selection starts and where it stands", () => {
    it("selects beside the message being read, never beside a reply that has since taken its row", async () => {
      // A conversation's row shows its newest message, and a reply arriving makes that another one
      // while the reader goes on showing the one opened. Selecting beside the row's message would
      // throw away a reply nobody has seen, and leave the one being read where it is.
      /** Six rows, the first a conversation shown by the message named. */
      const conversationShownBy =
        (shownBy: string, of: number, epoch: string) =>
        async (request: { offset: number }) => {
          const built = page(request.offset, 6);
          return {
            ...built,
            viewEpoch: epoch,
            rows: built.rows.map((row, at) =>
              request.offset + at === 0
                ? {
                    ...row,
                    messageId: shownBy,
                    inConversation: of,
                    conversationId: "a",
                  }
                : row,
            ),
          };
        };
      const { opened, chose, view } = (() => {
        windowFor.mockImplementation(conversationShownBy("1", 2, "1"));
        const opened = vi.fn();
        const chose = vi.fn();
        const drawn = (generation: number) => (
          <I18nProvider initial="en">
            <MessageList
              scope={{ kind: "everything" }}
              onOpen={opened}
              onChoose={chose}
              generation={generation}
            />
          </I18nProvider>
        );
        const view = render(drawn(0));
        return {
          opened,
          chose,
          view: { again: (at: number) => view.rerender(drawn(at)) },
        };
      })();
      await settled();
      click(0);
      await waitFor(() =>
        expect(opened).toHaveBeenLastCalledWith({
          messageId: "1",
          folderId: "1",
        }),
      );

      windowFor.mockImplementation(conversationShownBy("the-reply", 3, "2"));
      view.again(1);
      await waitFor(() =>
        expect(windowFor).toHaveBeenLastCalledWith(
          expect.objectContaining({ offset: 0 }),
        ),
      );
      await act(async () => {});

      click(2, ADDING);
      expect(choiceOf(chose)).toBeNull();
      await waitFor(() =>
        expect(opened).toHaveBeenLastCalledWith({
          messageId: "3",
          folderId: "1",
        }),
      );
    });

    it("leaves several selected as they are when a row nothing can be done to is clicked with Cmd", async () => {
      windowFor.mockImplementation(async (request) => {
        const built = page(request.offset, 6);
        return {
          ...built,
          rows: built.rows.map((row, at) =>
            at === 4 ? { ...row, folderId: null } : row,
          ),
        };
      });
      const opened = vi.fn();
      const chose = vi.fn();
      render(
        <I18nProvider initial="en">
          <MessageList
            scope={{ kind: "folder", folderId: "1" }}
            onOpen={opened}
            onChoose={chose}
          />
        </I18nProvider>,
      );
      await settled();
      click(1);
      click(3, ADDING);
      opened.mockClear();

      click(4, ADDING);

      expect(ids(choiceOf(chose))).toEqual(["2", "4"]);
      expect(opened).not.toHaveBeenCalled();
    });

    it("takes a row out with Cmd+click where it was clicked, without scrolling the list away", async () => {
      const { chose } = renderSeveral();
      await settled();
      click(1);
      click(3, ADDING);
      click(5, ADDING);
      const scrolled = vi.spyOn(HTMLElement.prototype, "scrollTo");

      click(5, ADDING);

      expect(ids(choiceOf(chose))).toEqual(["2", "4"]);
      expect(scrolled).not.toHaveBeenCalled();
      expect(
        screen.getByRole("listbox").getAttribute("aria-activedescendant"),
      ).toBe("message-list-row-5");
      scrolled.mockRestore();
    });

    it("keeps the selection when something else is filed, and ends it when any of it is", async () => {
      const { chose, tell } = renderSeveral();
      await settled();
      click(1);
      click(3, ADDING);

      tell({ messageId: "6", state: "gone", folderId: "1" });
      await act(async () => {});
      expect(ids(choiceOf(chose))).toEqual(["2", "4"]);

      tell({ messageId: "4", state: "gone", folderId: "1" });
      await waitFor(() => expect(choiceOf(chose)).toBeNull());
    });

    it("stretches with Shift and an arrow from where the selection stands after mail has arrived above it", async () => {
      const { chose, passed } = renderSeveral(10);
      await settled();
      const list = screen.getByRole("listbox");
      click(2);
      fireEvent.keyDown(list, { key: "ArrowDown", shiftKey: true });
      fireEvent.keyDown(list, { key: "ArrowDown", shiftKey: true });
      expect(ids(choiceOf(chose))).toEqual(["3", "4", "5"]);

      // A message arrives at the top: every row moves down one.
      windowFor.mockImplementation(async (request) => {
        const built = page(request.offset, 11);
        return {
          ...built,
          viewEpoch: "2",
          rows: built.rows.map((row, at) =>
            request.offset + at === 0
              ? { ...row, messageId: "new" }
              : { ...row, messageId: `${request.offset + at}` },
          ),
        };
      });
      passed();
      await waitFor(() =>
        expect(list.getAttribute("aria-activedescendant")).toBe(
          "message-list-row-5",
        ),
      );

      fireEvent.keyDown(list, { key: "ArrowDown", shiftKey: true });

      expect(ids(choiceOf(chose))).toEqual(["3", "4", "5", "6"]);
    });

    it("says aloud how many are selected, which nothing on the list itself does", async () => {
      renderSeveral();
      await settled();
      click(1);
      click(3, ADDING);

      const said = screen.getByText("2 messages selected");
      expect(said.getAttribute("aria-live")).toBe("polite");

      click(5);
      await waitFor(() => expect(said.textContent).toBe(""));
    });
  });

  describe("walking the list without reading it", () => {
    it("moves the outline with Option and an arrow, reading nothing, and selects the row there with Space", async () => {
      const { opened, chose } = renderSeveral();
      await settled();
      const list = screen.getByRole("listbox");
      click(1);
      await waitFor(() =>
        expect(opened).toHaveBeenLastCalledWith({
          messageId: "2",
          folderId: "1",
        }),
      );
      opened.mockClear();

      fireEvent.keyDown(list, { key: "ArrowDown", altKey: true });

      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-2",
      );
      // The message being read stays the one selected, and nothing else is opened.
      expect([selected(1), selected(2)]).toEqual(["true", "false"]);
      expect(opened).not.toHaveBeenCalled();
      expect(choiceOf(chose)).toBeNull();

      // The menu bar still acts on the message being read, wherever the outline has gone.
      await waitFor(() =>
        expect(menuOffers).toHaveBeenLastCalledWith(
          expect.objectContaining({ archive: true, markUnread: true }),
        ),
      );

      fireEvent.keyDown(list, { key: " " });

      expect(ids(choiceOf(chose))).toEqual(["2", "3"]);
      expect(opened).toHaveBeenLastCalledWith(null);
    });

    it("moves among several with Option and an arrow, and puts rows in or takes them out with Space", async () => {
      const { chose } = renderSeveral();
      await settled();
      const list = screen.getByRole("listbox");
      click(1);
      click(3, ADDING);

      fireEvent.keyDown(list, { key: "ArrowDown", altKey: true });
      expect(ids(choiceOf(chose))).toEqual(["2", "4"]);
      fireEvent.keyDown(list, { key: " " });
      expect(ids(choiceOf(chose))).toEqual(["2", "4", "5"]);

      fireEvent.keyDown(list, { key: "ArrowUp", altKey: true });
      fireEvent.keyDown(list, { key: " " });
      expect(ids(choiceOf(chose))).toEqual(["2", "5"]);
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-3",
      );
    });
  });

  describe("in the trash", () => {
    beforeEach(() => {
      tree.mockResolvedValue({
        askedThrough: 0,
        accounts: [
          {
            accountId: "acc-1",
            email: "zeta@example.com",
            displayName: "Zeta Quorin",
            collapsed: false,
            place: 0,
            signsIn: "password" as const,
            answered: true,
            archive: "3",
            unread: 0,
            folders: [
              {
                folderId: "1",
                name: "Trash",
                role: "trash",
                total: 6,
                unread: 0,
                draftsHere: 0,
                canReceive: true,
                canBeChanged: false,
              },
              {
                folderId: "3",
                name: "Archive",
                role: "archive",
                total: 0,
                unread: 0,
                draftsHere: 0,
                canReceive: true,
                canBeChanged: false,
              },
            ],
          },
        ],
      } as never);
    });

    it("asks before deleting several for good by the key, and keeps them when the answer is no", async () => {
      const { chose, filedOut } = renderSeveral();
      await settled();
      await waitFor(() => expect(tree).toHaveBeenCalled());
      await act(async () => {});
      const list = screen.getByRole("listbox");
      click(1);
      click(3, ADDING);

      fireEvent.keyDown(list, { key: "Delete" });
      expect(
        await screen.findByRole("alertdialog", {
          name: "Delete these 2 messages for good?",
        }),
      ).toBeTruthy();
      fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
      await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
      expect(deletingMany).not.toHaveBeenCalled();
      expect(ids(choiceOf(chose))).toEqual(["2", "4"]);

      fireEvent.keyDown(list, { key: "Delete" });
      await screen.findByRole("alertdialog");
      fireEvent.click(screen.getByRole("button", { name: "Delete for good" }));

      await waitFor(() =>
        expect(deletingMany).toHaveBeenCalledWith(
          [
            { messageId: "2", folderId: "1" },
            { messageId: "4", folderId: "1" },
          ],
          true,
        ),
      );
      await waitFor(() =>
        expect(filedOut).toHaveBeenCalledWith(
          expect.objectContaining({ messageId: "2", what: "erased" }),
        ),
      );
    });

    it("asks before deleting the message being read for good, by the key and by the menu bar", async () => {
      deleting.mockResolvedValue(true);
      const { filedOut } = renderSeveral();
      await settled();
      await waitFor(() => expect(tree).toHaveBeenCalled());
      const list = screen.getByRole("listbox");
      click(1);
      await waitFor(() =>
        expect(menuOffers).toHaveBeenLastCalledWith(
          expect.objectContaining({ moveToTrash: false, deleteForGood: true }),
        ),
      );

      act(() => chooseInTheMenu({ item: "deleteForGood" }));
      expect(
        await screen.findByRole("alertdialog", {
          name: "Delete this message for good?",
        }),
      ).toBeTruthy();
      fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
      await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());

      fireEvent.keyDown(list, { key: "Delete" });
      await screen.findByRole("alertdialog");
      fireEvent.click(screen.getByRole("button", { name: "Delete for good" }));

      await waitFor(() =>
        expect(deleting).toHaveBeenCalledWith("2", "1", true),
      );
      expect(deleting).toHaveBeenCalledTimes(1);
      await waitFor(() =>
        expect(filedOut).toHaveBeenCalledWith({
          messageId: "2",
          folderId: "1",
          what: "erased",
        }),
      );
    });

    it("offers to delete for good from a row's menu", async () => {
      renderSeveral();
      await settled();
      await waitFor(() => expect(tree).toHaveBeenCalled());

      fireEvent.contextMenu(screen.getByText("Subject 2"));

      expect(
        await screen.findByRole("menuitem", { name: "Delete for good…" }),
      ).toBeTruthy();
      expect(
        screen.queryByRole("menuitem", { name: "Move to trash" }),
      ).toBeNull();
    });
  });

  describe("what the folders say", () => {
    it("greys archiving out in a row's menu where the account has nowhere to archive to", async () => {
      tree.mockResolvedValue({
        askedThrough: 0,
        accounts: [
          {
            accountId: "acc-1",
            email: "zeta@example.com",
            displayName: "Zeta Quorin",
            collapsed: false,
            place: 0,
            signsIn: "password" as const,
            answered: true,
            archive: null,
            unread: 0,
            folders: [
              {
                folderId: "1",
                name: "INBOX",
                role: "inbox",
                total: 6,
                unread: 0,
                draftsHere: 0,
                canReceive: true,
                canBeChanged: false,
              },
            ],
          },
        ],
      } as never);
      renderSeveral();
      await settled();
      await waitFor(() => expect(tree).toHaveBeenCalled());
      await act(async () => {});

      fireEvent.contextMenu(screen.getByText("Subject 2"));
      const archive = await screen.findByRole("menuitem", { name: "Archive" });

      expect(archive.getAttribute("aria-disabled")).toBe("true");
    });

    it("says what the core refused a press on one message with, to whoever says it under the list", async () => {
      archiving.mockRejectedValue({
        code: "internal",
        message: "",
        path: null,
      });
      windowFor.mockImplementation(async (request) => page(request.offset, 6));
      const refused = vi.fn();
      render(
        <I18nProvider initial="en">
          <MessageList
            scope={{ kind: "folder", folderId: "1" }}
            onOpen={vi.fn()}
            onRefused={refused}
          />
        </I18nProvider>,
      );
      await settled();
      await waitFor(() => expect(tree).toHaveBeenCalled());

      fireEvent.contextMenu(screen.getByText("Subject 2"));
      fireEvent.click(await screen.findByRole("menuitem", { name: "Archive" }));

      await waitFor(() =>
        expect(refused).toHaveBeenCalledWith({
          code: "internal",
          message: "",
          path: null,
        }),
      );
    });

    it("moves the message being read from the menu bar's Move To, into a folder it offered", async () => {
      moving.mockResolvedValue(true);
      renderSeveral();
      await settled();
      click(1);
      await waitFor(() =>
        expect(menuOffers).toHaveBeenLastCalledWith(
          expect.objectContaining({
            places: [
              { folderId: "3", name: "Archive" },
              { folderId: "4", name: "Projects" },
            ],
          }),
        ),
      );

      act(() => chooseInTheMenu({ item: "moveTo", folder: "9" }));
      expect(moving).not.toHaveBeenCalled();

      act(() => chooseInTheMenu({ item: "moveTo", folder: "4" }));
      await waitFor(() => expect(moving).toHaveBeenCalledWith("2", "1", "4"));
    });
  });

  describe("what a press and a walk leave behind", () => {
    function selectAll() {
      fireEvent.keyDown(screen.getByRole("listbox"), {
        key: "a",
        code: "KeyA",
        ...(systemHere() === "mac" ? { metaKey: true } : { ctrlKey: true }),
      });
    }

    /** The members of the view held back until the test lets them come. */
    function namingHeldBack() {
      let named: () => void = () => {};
      const naming = members.getMockImplementation()!;
      members.mockImplementation(
        (request) =>
          new Promise((done) => (named = () => done(naming(request)))),
      );
      return () => act(async () => named());
    }

    it("opens nothing a press took when the press was larger than the rows the list holds", async () => {
      const { opened, chose, tell } = renderSeveral(PAGE_SIZE + 50);
      await settled();
      click(1);
      selectAll();
      await waitFor(() =>
        expect(choiceOf(chose)?.chosen).toHaveLength(PAGE_SIZE + 50),
      );
      const [first, ...others] = choiceOf(chose)!.chosen;
      marking.mockClear();
      opened.mockClear();

      tell({ ...first!, state: "gone", others });
      await act(() => new Promise((done) => setTimeout(done, LEAVING_MS * 2)));

      expect(opened).toHaveBeenLastCalledWith(null);
      expect(marking).not.toHaveBeenCalled();
    });

    it("drops a press made while every message is being named once another choice is made meanwhile", async () => {
      const named = namingHeldBack();
      const { chose } = renderSeveral(PAGE_SIZE + 20);
      await settled();
      click(1);

      selectAll();
      fireEvent.keyDown(screen.getByRole("listbox"), { key: "Delete" });
      click(3, ADDING);
      await named();
      // Long enough for a press that went ahead to have reached the core.
      await act(() => new Promise((done) => setTimeout(done, 20)));

      expect(deletingMany).not.toHaveBeenCalled();
      expect(choiceOf(chose)).not.toBeNull();
    });

    it("drops a mark made while every message is being named once another choice is made meanwhile", async () => {
      const named = namingHeldBack();
      renderSeveral(PAGE_SIZE + 20);
      await settled();
      click(1);
      markingMany.mockClear();

      selectAll();
      fireEvent.keyDown(screen.getByRole("listbox"), { key: "u" });
      click(3, ADDING);
      await named();
      await act(() => new Promise((done) => setTimeout(done, 20)));

      expect(markingMany).not.toHaveBeenCalled();
    });

    it("moves to the trash rather than deleting for good what the selection grew to hold outside it", async () => {
      tree.mockResolvedValue({
        askedThrough: 0,
        accounts: [
          {
            accountId: "acc-1",
            email: "zeta@example.com",
            displayName: "Zeta Quorin",
            collapsed: false,
            place: 0,
            signsIn: "password" as const,
            answered: true,
            archive: null,
            unread: 0,
            folders: [
              {
                folderId: "1",
                name: "Trash",
                role: "trash",
                total: 6,
                unread: 0,
                draftsHere: 0,
                canReceive: true,
                canBeChanged: false,
              },
              {
                folderId: "4",
                name: "Projects",
                role: "custom",
                total: 1,
                unread: 0,
                draftsHere: 0,
                canReceive: true,
                canBeChanged: true,
              },
            ],
          },
        ],
      } as never);
      let named: () => void = () => {};
      members.mockImplementation(
        () =>
          new Promise((done) => {
            named = () =>
              done([
                ...page(0, 6).rows.map((row) => ({
                  messageId: row.messageId,
                  folderId: "1",
                  unread: row.unread,
                  flagged: row.flagged,
                })),
                {
                  messageId: "elsewhere",
                  folderId: "4",
                  unread: false,
                  flagged: false,
                },
              ]);
          }),
      );
      const { chose } = renderSeveral(PAGE_SIZE + 20);
      await settled();
      await waitFor(() => expect(tree).toHaveBeenCalled());
      click(1);
      selectAll();
      await waitFor(() =>
        expect(menuOffers).toHaveBeenLastCalledWith(
          expect.objectContaining({ deleteForGood: true }),
        ),
      );

      act(() => chooseInTheMenu({ item: "deleteForGood" }));
      await act(async () => named());

      await waitFor(() => expect(deletingMany).toHaveBeenCalledTimes(1));
      expect(deletingMany.mock.calls[0]?.[1]).not.toBe(true);
      expect(screen.queryByRole("alertdialog")).toBeNull();
      expect(ids(choiceOf(chose))).toContain("elsewhere");
    });

    it("reads on from the message being read when it is filed while the place walks", async () => {
      const { opened, tell } = renderSeveral();
      await settled();
      const list = screen.getByRole("listbox");
      click(1);
      fireEvent.keyDown(list, { key: "ArrowDown", altKey: true });

      tell({ messageId: "2", state: "gone", folderId: "1" });

      await waitFor(() =>
        expect(opened).toHaveBeenLastCalledWith({
          messageId: "3",
          folderId: "1",
        }),
      );
    });

    it("moves the place off a row filed while it walks, and reads nothing there", async () => {
      const { opened, tell } = renderSeveral();
      await settled();
      const list = screen.getByRole("listbox");
      click(1);
      fireEvent.keyDown(list, { key: "ArrowDown", altKey: true });
      opened.mockClear();

      tell({ messageId: "3", state: "gone", folderId: "1" });
      await act(() => new Promise((done) => setTimeout(done, LEAVING_MS * 2)));

      expect(opened).not.toHaveBeenCalled();
      // The place stands on the row that came up, and the message being read is still drawn chosen.
      expect(list.getAttribute("aria-activedescendant")).toBe(
        "message-list-row-2",
      );
      expect(selected(1)).toBe("true");
    });

    it("throws away the message being read, not the outlined row, with Delete while the place walks", async () => {
      renderSeveral();
      await settled();
      const list = screen.getByRole("listbox");
      click(1);
      fireEvent.keyDown(list, { key: "ArrowDown", altKey: true });

      fireEvent.keyDown(list, { key: "Delete" });

      await waitFor(() =>
        expect(deleting).toHaveBeenCalledWith("2", "1", false),
      );
      expect(deleting).toHaveBeenCalledTimes(1);
    });

    it("keeps several selected, and reads nothing, when the row under the place alone is filed", async () => {
      const { opened, chose, tell } = renderSeveral(8);
      await settled();
      click(1);
      click(3, ADDING);
      click(5, ADDING);
      click(5, ADDING);
      opened.mockClear();

      tell({ messageId: "6", state: "gone", folderId: "1" });
      await act(() => new Promise((done) => setTimeout(done, LEAVING_MS * 2)));

      expect(ids(choiceOf(chose))).toEqual(["2", "4"]);
      expect(opened).not.toHaveBeenCalled();
    });

    it("follows a dot clicked on a selected message, so the pane offers the mark that changes something", async () => {
      const { chose } = renderSeveral(8);
      await settled();
      click(4);
      click(5, ADDING);
      expect(choiceOf(chose)?.unread).toBe(true);

      const row = document.getElementById("message-list-row-5")!;
      fireEvent.click(
        row.querySelector<HTMLButtonElement>(
          'button[aria-label="Mark as read"]',
        )!,
      );

      await waitFor(() => expect(choiceOf(chose)?.unread).toBe(false));
    });

    it("plays nothing out for a message the core did not file, being where it was asked to go", async () => {
      archiving.mockResolvedValue(false);
      const { filedOut } = renderSeveral();
      await settled();

      fireEvent.contextMenu(screen.getByText("Subject 2"));
      fireEvent.click(await screen.findByRole("menuitem", { name: "Archive" }));

      await waitFor(() => expect(archiving).toHaveBeenCalledWith("3", "1"));
      await act(async () => {});
      expect(filedOut).not.toHaveBeenCalled();
    });
  });

  describe("every message at once", () => {
    function selectAllByKey() {
      fireEvent.keyDown(screen.getByRole("listbox"), {
        key: "a",
        code: "KeyA",
        ...(systemHere() === "mac" ? { metaKey: true } : { ctrlKey: true }),
      });
    }

    it("selects every message with Cmd+A: what the list holds at once, and the rest as the core names it", async () => {
      const { opened, chose } = renderSeveral(PAGE_SIZE * 2 + 50);
      await settled();
      click(1);
      windowFor.mockClear();

      selectAllByKey();

      expect(opened).toHaveBeenLastCalledWith(null);
      expect(choiceOf(chose)?.chosen).toHaveLength(PAGE_SIZE);
      await waitFor(() =>
        expect(choiceOf(chose)?.chosen).toHaveLength(PAGE_SIZE * 2 + 50),
      );
      // Named once, and not read: a hundred thousand rows are not a thousand pages to draw.
      expect(members).toHaveBeenCalledTimes(1);
      const asked = windowFor.mock.calls.map(([request]) => request.offset);
      expect(asked).not.toContain(PAGE_SIZE * 2);
      // The list is not scrolled, and its own selection stays where it was.
      expect(
        screen.getByRole("listbox").getAttribute("aria-activedescendant"),
      ).toBe("message-list-row-1");
    });

    it("waits for every message to be named before a press made meanwhile, and presses all of them", async () => {
      // Pressed while the core is naming the rest, a press that did not wait would throw away the
      // first page and open one of the others.
      let named: () => void = () => {};
      const naming = members.getMockImplementation()!;
      members.mockImplementation(
        (request) =>
          new Promise((done) => (named = () => done(naming(request)))),
      );
      const { chose } = renderSeveral(PAGE_SIZE + 20);
      await settled();
      const list = screen.getByRole("listbox");
      click(1);

      selectAllByKey();
      fireEvent.keyDown(list, { key: "Delete" });
      await act(async () => {});
      expect(deletingMany).not.toHaveBeenCalled();

      await act(async () => named());

      await waitFor(() => expect(deletingMany).toHaveBeenCalledTimes(1));
      expect(deletingMany.mock.calls[0]?.[0]).toHaveLength(PAGE_SIZE + 20);
      expect(choiceOf(chose)?.chosen).toHaveLength(PAGE_SIZE + 20);
    });

    it("keeps what the list holds selected when the core cannot name the rest, and asks no more", async () => {
      members.mockRejectedValue({
        code: "storageUnavailable",
        message: "",
        path: null,
      });
      const { chose } = renderSeveral(PAGE_SIZE + 20);
      await settled();

      selectAllByKey();
      // Pressed while the rest was being named: a press on all of them, which the core could not
      // name, and so made on nothing.
      fireEvent.keyDown(screen.getByRole("listbox"), { key: "Delete" });

      await waitFor(() => expect(members).toHaveBeenCalledTimes(1));
      await act(() => new Promise((done) => setTimeout(done, 20)));
      expect(choiceOf(chose)?.chosen).toHaveLength(PAGE_SIZE);
      expect(choiceOf(chose)?.refused?.code).toBe("storageUnavailable");
      expect(members).toHaveBeenCalledTimes(1);
      expect(deletingMany).not.toHaveBeenCalled();
    });

    it("selects every message from the menu bar's Select All while the list has the keys", async () => {
      // The system's item asks the page to select everything, and the page hears it from its body
      // first, measured on the engine.
      const { chose } = renderSeveral();
      await settled();
      const list = screen.getByRole("listbox");
      act(() => list.focus());

      const asked = new Event("selectstart", {
        bubbles: true,
        cancelable: true,
      });
      act(() => {
        document.body.dispatchEvent(asked);
      });

      expect(ids(choiceOf(chose))).toEqual(["1", "2", "3", "4", "5", "6"]);
      expect(asked.defaultPrevented).toBe(true);
    });

    it("leaves the menu's Select All to whatever else has the keys", async () => {
      const { chose } = renderSeveral();
      await settled();
      const field = document.createElement("input");
      document.body.append(field);
      act(() => field.focus());

      const asked = new Event("selectstart", {
        bubbles: true,
        cancelable: true,
      });
      act(() => {
        document.body.dispatchEvent(asked);
      });
      field.remove();

      expect(choiceOf(chose)).toBeNull();
      expect(asked.defaultPrevented).toBe(false);
    });

    it("reads the one message of a folder that holds one, and selects nothing in an empty one", async () => {
      const { opened, chose } = renderSeveral(1);
      await settled();

      selectAllByKey();

      expect(choiceOf(chose)).toBeNull();
      await waitFor(() =>
        expect(opened).toHaveBeenLastCalledWith({
          messageId: "1",
          folderId: "1",
        }),
      );
    });
  });

  describe("moving from a row's menu", () => {
    async function moveFromTheMenuOf(subject: string) {
      fireEvent.contextMenu(screen.getByText(subject));
      fireEvent.keyDown(
        await screen.findByRole("menuitem", { name: "Move to" }),
        { key: "ArrowRight" },
      );
      fireEvent.click(
        await screen.findByRole("menuitem", { name: "Projects" }),
      );
    }

    it("moves the message of a row to a folder of its account, from the folders the list has read", async () => {
      const { filedOut } = renderSeveral();
      await settled();
      await waitFor(() => expect(tree).toHaveBeenCalledTimes(1));

      await moveFromTheMenuOf("Subject 2");

      await waitFor(() => expect(moving).toHaveBeenCalledWith("3", "1", "4"));
      await waitFor(() =>
        expect(filedOut).toHaveBeenCalledWith({
          messageId: "3",
          folderId: "1",
          what: "moved",
        }),
      );
      // The folder it is in is not somewhere to move it to.
      expect(screen.queryByRole("menuitem", { name: "Inbox" })).toBeNull();
    });

    it("moves every selected message from the menu of one of them, as one press", async () => {
      const { filedOut } = renderSeveral();
      await settled();
      click(1);
      click(3, ADDING);

      await moveFromTheMenuOf("Subject 3");

      await waitFor(() =>
        expect(movingMany).toHaveBeenCalledWith(
          [
            { messageId: "2", folderId: "1" },
            { messageId: "4", folderId: "1" },
          ],
          "4",
        ),
      );
      await waitFor(() =>
        expect(filedOut).toHaveBeenCalledWith(
          expect.objectContaining({ what: "moved", messageId: "2" }),
        ),
      );
      expect(moving).not.toHaveBeenCalled();
    });
  });

  describe("picking a row up", () => {
    afterEach(putMailDown);

    /** Starts a drag on the row under a subject, the way the engine does. */
    function pickUp(subject: string) {
      const row = screen.getByText(subject).closest<HTMLElement>("[role=option]")!;
      const setData = vi.fn();
      const began = fireEvent.dragStart(row, {
        dataTransfer: { setData, effectAllowed: "" },
      });
      return { row, setData, began };
    }

    it("carries the message of a row to the folders its Move To offers, and files it there as Move To does", async () => {
      const { filedOut } = renderSeveral();
      await settled();
      await waitFor(() => expect(tree).toHaveBeenCalledTimes(1));

      const { began, setData } = pickUp("Subject 2");

      expect(began).toBe(true);
      expect(carriedMail()?.into).toEqual(["3", "4"]);
      // Under the window's own type alone: dropped on another application, it hands over nothing
      // that application reads.
      expect(setData.mock.calls).toEqual([[CARRYING_MAIL, "3"]]);

      act(() => carriedMail()!.fileInto("4"));

      await waitFor(() => expect(moving).toHaveBeenCalledWith("3", "1", "4"));
      await waitFor(() =>
        expect(filedOut).toHaveBeenCalledWith({
          messageId: "3",
          folderId: "1",
          what: "moved",
        }),
      );
    });

    it("carries every selected message from a row among them, and files them as one press", async () => {
      renderSeveral();
      await settled();
      await waitFor(() => expect(tree).toHaveBeenCalledTimes(1));
      click(1);
      click(3, ADDING);

      pickUp("Subject 3");
      act(() => carriedMail()!.fileInto("4"));

      await waitFor(() =>
        expect(movingMany).toHaveBeenCalledWith(
          [
            { messageId: "2", folderId: "1" },
            { messageId: "4", folderId: "1" },
          ],
          "4",
        ),
      );
      expect(moving).not.toHaveBeenCalled();
    });

    it("carries only its own message from a row outside the selection, as its menu does", async () => {
      renderSeveral();
      await settled();
      await waitFor(() => expect(tree).toHaveBeenCalledTimes(1));
      click(1);
      click(3, ADDING);

      pickUp("Subject 2");
      act(() => carriedMail()!.fileInto("4"));

      await waitFor(() => expect(moving).toHaveBeenCalledWith("3", "1", "4"));
      expect(movingMany).not.toHaveBeenCalled();
    });

    it("can still be picked up with the window behaving like an application", async () => {
      // The window cancels every drag at the document, so that nothing in it can be carried out.
      // A row that does not say it is the window's own is cancelled there, above every handler.
      const undo = applyNativeFeel();
      renderSeveral();
      await settled();
      await waitFor(() => expect(tree).toHaveBeenCalledTimes(1));

      const { began } = pickUp("Subject 2");

      expect(began, "the drag was cancelled before it began").toBe(true);
      expect(carriedMail()).not.toBeNull();
      undo();
    });

    it("picks nothing up while Move To offers nowhere, as before the folders are read", async () => {
      tree.mockReturnValue(new Promise(() => {}));
      renderSeveral();
      await settled();

      const { began, setData } = pickUp("Subject 2");

      expect(began).toBe(false);
      expect(setData).not.toHaveBeenCalled();
      expect(carriedMail()).toBeNull();
    });

    it("puts it down when the drag ends, dropped or not", async () => {
      renderSeveral();
      await settled();
      await waitFor(() => expect(tree).toHaveBeenCalledTimes(1));
      const { row } = pickUp("Subject 2");

      fireEvent.dragEnd(row);

      expect(carriedMail()).toBeNull();
    });
  });

  describe("the menu bar's Message menu", () => {
    const OFF = {
      archive: false,
      moveToJunk: false,
      notJunk: false,
      moveToTrash: false,
      deleteForGood: false,
      markRead: false,
      markUnread: false,
      flag: false,
      unflag: false,
      nextUnread: false,
      previousUnread: false,
      places: [],
    };
    /** What a list of mail offers with none of it read or selected: to go to an unread message. */
    const NOTHING_READ = { ...OFF, nextUnread: true, previousUnread: true };
    /** Where a message of the inbox could be moved, as the menu names the folders. */
    const PLACES = [
      { folderId: "3", name: "Archive" },
      { folderId: "4", name: "Projects" },
    ];

    function lastOffered() {
      const calls = menuOffers.mock.calls;
      return calls[calls.length - 1]?.[0];
    }

    it("offers only to go to an unread message until one is read, and then what can be done to it", async () => {
      renderSeveral();
      await settled();
      await waitFor(() => expect(lastOffered()).toEqual(NOTHING_READ));

      // "Subject 1" is read, so marking it read would change nothing.
      click(1);

      await waitFor(() =>
        expect(lastOffered()).toEqual({
          archive: true,
          moveToJunk: false,
          notJunk: false,
          moveToTrash: true,
          deleteForGood: false,
          markRead: false,
          markUnread: true,
          flag: true,
          unflag: false,
          nextUnread: true,
          previousUnread: true,
          places: PLACES,
        }),
      );
    });

    it("does to the message being read what its item says, as its row's menu does", async () => {
      const { filedOut } = renderSeveral();
      await settled();
      click(1);
      await waitFor(() => expect(lastOffered()?.archive).toBe(true));

      act(() => chooseInTheMenu({ item: "archive" }));

      await waitFor(() => expect(archiving).toHaveBeenCalledWith("2", "1"));
      await waitFor(() =>
        expect(filedOut).toHaveBeenCalledWith({
          messageId: "2",
          folderId: "1",
          what: "archived",
        }),
      );
    });

    it("marks the message being read unread, and offers to mark it read again", async () => {
      renderSeveral();
      await settled();
      click(1);
      await waitFor(() => expect(lastOffered()?.markUnread).toBe(true));
      marking.mockClear();

      act(() => chooseInTheMenu({ item: "markUnread" }));

      expect(marking).toHaveBeenCalledWith("2", "1", false);
      await waitFor(() =>
        expect(lastOffered()).toEqual({
          archive: true,
          moveToJunk: false,
          notJunk: false,
          moveToTrash: true,
          deleteForGood: false,
          markRead: true,
          markUnread: false,
          flag: true,
          unflag: false,
          nextUnread: true,
          previousUnread: true,
          places: PLACES,
        }),
      );
    });

    it("does nothing for an item it has greyed out", async () => {
      renderSeveral();
      await settled();
      click(1);
      await waitFor(() => expect(lastOffered()?.markRead).toBe(false));
      marking.mockClear();

      act(() => chooseInTheMenu({ item: "markRead" }));

      expect(marking).not.toHaveBeenCalled();
    });

    it("acts on every selected message while several are, as one press", async () => {
      renderSeveral(8);
      await settled();
      click(4);
      click(5, ADDING);
      await waitFor(() =>
        expect(lastOffered()).toEqual({
          archive: true,
          moveToJunk: false,
          notJunk: false,
          moveToTrash: true,
          deleteForGood: false,
          markRead: true,
          markUnread: true,
          flag: true,
          unflag: false,
          nextUnread: true,
          previousUnread: true,
          places: PLACES,
        }),
      );

      act(() => chooseInTheMenu({ item: "moveToTrash" }));

      await waitFor(() =>
        expect(deletingMany).toHaveBeenCalledWith([
          { messageId: "5", folderId: "1" },
          { messageId: "6", folderId: "1" },
        ]),
      );
      expect(deleting).not.toHaveBeenCalled();
    });

    it("offers nothing under a panel, and acts on nothing there", async () => {
      windowFor.mockImplementation(async (request) => page(request.offset, 6));
      const drawn = (covered: boolean) => (
        <I18nProvider initial="en">
          <MessageList
            scope={{ kind: "folder", folderId: "1" }}
            onOpen={vi.fn()}
            covered={covered}
          />
        </I18nProvider>
      );
      const view = render(drawn(false));
      await settled();
      click(1);
      await waitFor(() => expect(lastOffered()?.archive).toBe(true));

      view.rerender(drawn(true));
      await waitFor(() => expect(lastOffered()).toEqual(OFF));
      archiving.mockClear();
      act(() => chooseInTheMenu({ item: "archive" }));

      expect(archiving).not.toHaveBeenCalled();
    });

    it("offers nothing in a list with no mail in it", async () => {
      renderSeveral(0);
      await waitFor(() => expect(windowFor).toHaveBeenCalled());
      await waitFor(() => expect(lastOffered()).toEqual(OFF));
      await new Promise((resolve) => setTimeout(resolve, 20));
      expect(lastOffered()).toEqual(OFF);

      act(() => chooseInTheMenu({ item: "nextUnread" }));
      expect(unreadFor).not.toHaveBeenCalled();
    });

    it("offers nothing once the list has gone", async () => {
      const { view } = renderSeveral();
      await settled();
      click(1);
      await waitFor(() => expect(lastOffered()?.archive).toBe(true));

      view.unmount();

      expect(lastOffered()).toEqual(OFF);
    });
  });
});

describe("the unread view, and the message read in it", () => {
  const ADDING_KEY =
    systemHere() === "mac" ? { metaKey: true } : { ctrlKey: true };

  /**
   * Messages, every one unread until the list marks it read, and the unread view as the core
   * answers it: the unread ones, and the one it is asked to keep.
   */
  function renderUnreadView({ unreadOnly = true, count = 6 } = {}) {
    const read = new Set<string>();
    marking.mockImplementation(async (messageId, _folderId, isRead) => {
      if (isRead) read.add(messageId);
      else read.delete(messageId);
      return 1;
    });
    windowFor.mockImplementation(async (request) => {
      const every = page(0, count, count).rows.map((row) => ({
        ...row,
        unread: !read.has(row.messageId),
      }));
      const shown = request.unreadOnly
        ? every.filter((row) => row.unread || row.messageId === request.keeping)
        : every;
      return {
        rows: shown.slice(request.offset, request.offset + request.limit),
        total: shown.length,
        viewEpoch: "1",
        notAnswering: [],
      };
    });
    const opened = vi.fn();
    let scope = { kind: "folder" as const, folderId: "1" };
    let only = unreadOnly;
    let generation = 0;

    const drawn = () => (
      <I18nProvider initial="en">
        <MessageList
          // Rebuilt on every render, as the window builds the one it shows.
          scope={{ ...scope }}
          unreadOnly={only}
          onOpen={opened}
          generation={generation}
        />
      </I18nProvider>
    );
    const view = render(drawn());

    return {
      opened,
      /** The core says the mail changed, and the list reads its pages again. */
      changed: () => {
        generation += 1;
        view.rerender(drawn());
      },
      showOnlyUnread: (on: boolean) => {
        only = on;
        view.rerender(drawn());
      },
      openFolder: (folderId: string) => {
        scope = { kind: "folder", folderId };
        view.rerender(drawn());
      },
    };
  }

  it("tells a reader with no eyes on the screen that it holds unread mail alone", async () => {
    const view = renderUnreadView({ unreadOnly: true });
    expect(await screen.findByRole("listbox", { name: "Unread messages" })).toBeTruthy();

    view.showOnlyUnread(false);

    expect(await screen.findByRole("listbox", { name: "Messages" })).toBeTruthy();
    expect(screen.queryByRole("listbox", { name: "Unread messages" })).toBeNull();
  });

  /** What the list asked the core for last. */
  function askedLast() {
    return windowFor.mock.calls[windowFor.mock.calls.length - 1]?.[0];
  }

  /** What the list told the reader to show, in order: a message, or nothing. */
  function openedIn(opened: ReturnType<typeof vi.fn>) {
    return opened.mock.calls.map(([one]) => one?.messageId ?? null);
  }

  /**
   * The list, once what it asked for has landed and it has stopped asking, whichever rows it
   * shows. A moment first, so an answer on its way lands before the asking is counted.
   */
  async function quiet() {
    await act(() => new Promise((done) => setTimeout(done, 20)));
    let asked = windowFor.mock.calls.length;
    await waitFor(() => {
      const now = windowFor.mock.calls.length;
      const still = now === asked;
      asked = now;
      expect(still, "the list is still asking for windows").toBe(true);
    });
  }

  /** The first message opened from the list, which opening marks read. */
  async function readTheFirst() {
    fireEvent.click(screen.getByText("Subject 0"));
    await waitFor(() => expect(marking).toHaveBeenCalledWith("1", "1", true));
  }

  it("goes on showing the message being read once it is read", async () => {
    const { opened, changed } = renderUnreadView();
    await settled();
    await readTheFirst();

    changed();
    await quiet();

    expect(askedLast()).toMatchObject({ unreadOnly: true, keeping: "1" });
    expect(screen.getByText("Subject 0")).toBeTruthy();
    expect(openedIn(opened)).toEqual(["1"]);
  });

  it("lets the message read before go once another is read, and the one read now stays chosen", async () => {
    const { opened } = renderUnreadView();
    await settled();
    await readTheFirst();

    fireEvent.keyDown(screen.getByRole("listbox"), { key: "ArrowDown" });
    await waitFor(() => expect(screen.queryByText("Subject 0")).toBeNull());
    // Followed by name into the rows read again, as the list follows the message being read.
    await waitFor(() =>
      expect(
        screen.getByRole("listbox").getAttribute("aria-activedescendant"),
      ).toBe("message-list-row-0"),
    );
    await quiet();

    expect(askedLast()).toMatchObject({ keeping: "2" });
    expect(document.getElementById("message-list-row-0")?.textContent).toContain(
      "Subject 1",
    );
    expect(openedIn(opened)).toEqual(["1", "2"]);
  });

  it("keeps the message read last while several messages are selected", async () => {
    const { changed } = renderUnreadView();
    await settled();
    await readTheFirst();

    fireEvent.click(screen.getByText("Subject 2"), ADDING_KEY);
    changed();
    await quiet();

    expect(askedLast()).toMatchObject({ keeping: "1" });
    expect(screen.getByText("Subject 0")).toBeTruthy();
    expect(
      document.getElementById("message-list-row-0")?.getAttribute("aria-selected"),
    ).toBe("true");
  });

  it("takes the message read last when every message of the unread view is selected", async () => {
    renderUnreadView({ count: PAGE_SIZE + 20 });
    await settled();
    await readTheFirst();

    fireEvent.keyDown(screen.getByRole("listbox"), {
      key: "a",
      code: "KeyA",
      ...ADDING_KEY,
    });

    await waitFor(() =>
      expect(members).toHaveBeenCalledWith({
        scope: { kind: "folder", folderId: "1" },
        unreadOnly: true,
        keeping: "1",
      }),
    );
  });

  it("looks for the next unread message in the view as it stands, the one being read in it", async () => {
    renderUnreadView();
    await settled();
    await readTheFirst();

    act(() => chooseInTheMenu({ item: "nextUnread" }));

    await waitFor(() =>
      expect(unreadFor).toHaveBeenCalledWith({
        scope: { kind: "folder", folderId: "1" },
        unreadOnly: true,
        keeping: "1",
        from: { row: 0, reading: "1", inside: false },
        up: false,
      }),
    );
  });

  it("keeps nothing where all mail is shown", async () => {
    const { changed } = renderUnreadView({ unreadOnly: false });
    await settled();
    await readTheFirst();

    changed();
    await quiet();

    expect(new Set(windowFor.mock.calls.map(([asked]) => asked.keeping))).toEqual(
      new Set([null]),
    );
  });

  it("keeps the message being read when unread mail alone comes to be shown", async () => {
    const { opened, showOnlyUnread } = renderUnreadView({ unreadOnly: false });
    await settled();
    await readTheFirst();

    showOnlyUnread(true);
    expect(await screen.findByText("Subject 0")).toBeTruthy();
    await quiet();

    expect(askedLast()).toMatchObject({ unreadOnly: true, keeping: "1" });
    expect(screen.getByText("Subject 0")).toBeTruthy();
    expect(openedIn(opened)).toEqual(["1"]);
  });

  it("keeps nothing read in a folder left behind once nothing is being read", async () => {
    const { openFolder } = renderUnreadView();
    await settled();
    await readTheFirst();
    fireEvent.click(screen.getByText("Subject 2"), ADDING_KEY);

    openFolder("2");
    await quiet();

    expect(askedLast()).toMatchObject({
      scope: { kind: "folder", folderId: "2" },
      keeping: null,
    });
  });
});

describe("junk", () => {
  const INBOX = { kind: "folder", folderId: "1" } as const;
  const JUNK = { kind: "folder", folderId: "6" } as const;
  /** A search, which finds mail in any folder. */
  const LOOKING = { kind: "looking", typed: "subject" } as const;
  /** A list where a row stands for a conversation. */
  const CONVERSATIONS = { kind: "everything" } as const;
  const ADDING = systemHere() === "mac" ? { metaKey: true } : { ctrlKey: true };
  const REFUSED = { code: "noJunk", message: "", path: null };

  /** One account with an inbox and a folder called Junk, which its server marks for it or not. */
  function keeping(marked: boolean) {
    const folder = (folderId: string, name: string, role: string) => ({
      folderId,
      name,
      role,
      total: 4,
      unread: 0,
      draftsHere: 0,
      canReceive: true,
      canBeChanged: false,
    });
    tree.mockResolvedValue({
      askedThrough: 0,
      accounts: [
        {
          accountId: "acc-1",
          email: "zeta@example.com",
          displayName: "Zeta Quorin",
          collapsed: false,
          place: 0,
          signsIn: "password" as const,
          answered: true,
          archive: null,
          unread: 0,
          folders: [
            folder("1", "INBOX", "inbox"),
            folder("6", "Junk", marked ? "junk" : "custom"),
          ],
        },
      ],
    } as never);
  }

  /** Four rows, those named in junk and the rest in the inbox, over the folders read. */
  async function renderJunk({
    scope = INBOX,
    inJunk = [],
    marked = true,
    first = {},
  }: {
    scope?: typeof INBOX | typeof JUNK | typeof LOOKING | typeof CONVERSATIONS;
    inJunk?: number[];
    marked?: boolean;
    first?: Partial<ListRowDto>;
  } = {}) {
    keeping(marked);
    windowFor.mockImplementation(async (request) => {
      const built = page(request.offset, 4);
      return {
        ...built,
        rows: built.rows.map((row, at) => ({
          ...row,
          folderId: inJunk.includes(at) ? "6" : "1",
          ...(at === 0 ? first : {}),
        })),
      };
    });
    const filedOut = vi.fn();
    const refused = vi.fn();
    const chose = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageList
          scope={scope}
          onFiled={filedOut}
          onRefused={refused}
          onChoose={chose}
        />
      </I18nProvider>,
    );
    await settled();
    await waitFor(() => expect(tree).toHaveBeenCalled());
    await act(async () => {});
    return {
      filedOut,
      refused,
      choice: () => chose.mock.lastCall?.[0] as Choice | null,
    };
  }

  function select(...rows: number[]) {
    rows.forEach((at, place) =>
      fireEvent.click(
        screen.getByText(`Subject ${at}`),
        place === 0 ? {} : ADDING,
      ),
    );
  }

  async function menuOf(subject: string) {
    fireEvent.contextMenu(screen.getByText(subject));
    return await screen.findByRole("menu");
  }

  const one = (messageId: string, folderId = "1") => ({ messageId, folderId });

  it("moves a message to junk from its row's menu, and tells that it was", async () => {
    const { filedOut } = await renderJunk();

    const menu = await menuOf("Subject 1");
    expect(within(menu).queryByRole("menuitem", { name: "Not junk" })).toBeNull();
    fireEvent.click(within(menu).getByRole("menuitem", { name: "Move to junk" }));

    expect(junking).toHaveBeenCalledWith([one("2")], true);
    await waitFor(() =>
      expect(filedOut).toHaveBeenCalledWith({ ...one("2"), what: "junked" }),
    );
  });

  it("takes a message out of junk from its row's menu in the junk folder", async () => {
    const { filedOut } = await renderJunk({
      scope: JUNK,
      inJunk: [0, 1, 2, 3],
    });

    const menu = await menuOf("Subject 1");
    expect(
      within(menu).queryByRole("menuitem", { name: "Move to junk" }),
    ).toBeNull();
    fireEvent.click(within(menu).getByRole("menuitem", { name: "Not junk" }));

    expect(junking).toHaveBeenCalledWith([one("2", "6")], false);
    await waitFor(() =>
      expect(filedOut).toHaveBeenCalledWith({
        ...one("2", "6"),
        what: "unjunked",
      }),
    );
  });

  it("greys junk out where the server marks no folder for it, whatever one is called", async () => {
    await renderJunk({ marked: false });

    const menu = await menuOf("Subject 1");
    const item = within(menu).getByRole("menuitem", { name: "Move to junk" });

    expect(item.getAttribute("aria-disabled")).toBe("true");
  });

  it("tells of nothing when the core moved nothing", async () => {
    junking.mockResolvedValue([]);
    const { filedOut, refused } = await renderJunk();

    const menu = await menuOf("Subject 1");
    await act(async () => {
      fireEvent.click(
        within(menu).getByRole("menuitem", { name: "Move to junk" }),
      );
    });

    expect(junking).toHaveBeenCalledTimes(1);
    expect(filedOut).not.toHaveBeenCalled();
    expect(refused).not.toHaveBeenCalled();
  });

  it("hands what the core refused to whoever says it under the list", async () => {
    junking.mockRejectedValue(REFUSED);
    const { filedOut, refused } = await renderJunk();

    const menu = await menuOf("Subject 1");
    fireEvent.click(within(menu).getByRole("menuitem", { name: "Move to junk" }));

    await waitFor(() => expect(refused).toHaveBeenCalledWith(REFUSED));
    expect(filedOut).not.toHaveBeenCalled();
  });

  describe("on several selected", () => {
    it("moves them all as one press, and tells which were moved", async () => {
      const { filedOut, choice } = await renderJunk();
      select(1, 2);

      await act(async () => choice()?.act({ what: "junk" }));

      expect(junking).toHaveBeenCalledTimes(1);
      expect(junking).toHaveBeenCalledWith([one("2"), one("3")], true);
      expect(filedOut).toHaveBeenCalledWith({
        ...one("2"),
        what: "junked",
        others: [one("3")],
      });
    });

    it("takes them out of junk once every one of them is in it", async () => {
      const { filedOut, choice } = await renderJunk({
        scope: JUNK,
        inJunk: [0, 1, 2, 3],
      });
      select(1, 2);

      await act(async () => choice()?.act({ what: "junk" }));

      expect(junking).toHaveBeenCalledWith(
        [one("2", "6"), one("3", "6")],
        false,
      );
      expect(filedOut).toHaveBeenCalledWith({
        ...one("2", "6"),
        what: "unjunked",
        others: [one("3", "6")],
      });
    });

    it("does what its control said, whatever has changed under the pointer since", async () => {
      const { choice } = await renderJunk({
        scope: JUNK,
        inJunk: [0, 1, 2, 3],
      });
      select(1, 2);

      await act(async () => choice()?.act({ what: "junk", junk: true }));

      expect(junking).toHaveBeenCalledWith([one("2", "6"), one("3", "6")], true);
    });

    it("moves them to junk while any of them is not in it, and tells of those that moved", async () => {
      junking.mockResolvedValue([one("3")]);
      const { filedOut, choice } = await renderJunk({
        scope: LOOKING,
        inJunk: [1],
      });
      select(1, 2);

      await act(async () => choice()?.act({ what: "junk" }));

      expect(junking).toHaveBeenCalledWith([one("2", "6"), one("3")], true);
      expect(filedOut).toHaveBeenCalledWith({
        ...one("3"),
        what: "junked",
        others: [],
      });
    });

    it("moves them all from the menu of one", async () => {
      await renderJunk();
      select(1, 2);

      const menu = await menuOf("Subject 2");
      fireEvent.click(
        within(menu).getByRole("menuitem", { name: "Move to junk" }),
      );

      await waitFor(() =>
        expect(junking).toHaveBeenCalledWith([one("2"), one("3")], true),
      );
      expect(junking).toHaveBeenCalledTimes(1);
    });

    it("says why when the press is refused, and tells of nothing moved", async () => {
      junking.mockRejectedValue(REFUSED);
      const { filedOut, choice } = await renderJunk();
      select(1, 2);

      await act(async () => choice()?.act({ what: "junk" }).catch(() => {}));

      expect(choice()?.refused).toEqual(REFUSED);
      expect(filedOut).not.toHaveBeenCalled();
    });
  });

  describe("from the menu bar", () => {
    const offered = () => menuOffers.mock.lastCall?.[0];

    it("moves the message being read to junk, and offers no way out of where it is not", async () => {
      await renderJunk();
      select(1);
      await waitFor(() =>
        expect(offered()).toMatchObject({ moveToJunk: true, notJunk: false }),
      );

      act(() => chooseInTheMenu({ item: "notJunk" }));
      expect(junking).not.toHaveBeenCalled();
      act(() => chooseInTheMenu({ item: "moveToJunk" }));

      expect(junking).toHaveBeenCalledWith([one("2")], true);
    });

    it("takes the message being read out of junk", async () => {
      await renderJunk({ scope: JUNK, inJunk: [0, 1, 2, 3] });
      select(1);
      await waitFor(() =>
        expect(offered()).toMatchObject({ moveToJunk: false, notJunk: true }),
      );

      act(() => chooseInTheMenu({ item: "notJunk" }));

      expect(junking).toHaveBeenCalledWith([one("2", "6")], false);
    });

    it("moves every selected message, as one press", async () => {
      await renderJunk();
      select(1, 2);
      await waitFor(() =>
        expect(offered()).toMatchObject({ moveToJunk: true, notJunk: false }),
      );

      act(() => chooseInTheMenu({ item: "moveToJunk" }));

      await waitFor(() =>
        expect(junking).toHaveBeenCalledWith([one("2"), one("3")], true),
      );
    });

    it("offers neither where the server marks no folder for junk", async () => {
      await renderJunk({ marked: false });
      select(1);
      await waitFor(() =>
        expect(offered()).toMatchObject({
          moveToTrash: true,
          moveToJunk: false,
          notJunk: false,
        }),
      );
    });

    it("offers neither for a message read inside an open conversation, which nothing files there", async () => {
      conversationFor.mockResolvedValue([
        { ...page(0, 1).rows[0], messageId: "older", subject: "Older reply" },
        { ...page(0, 1).rows[0], subject: "Newest reply" },
      ]);
      await renderJunk({
        scope: CONVERSATIONS,
        first: { inConversation: 2, conversationId: "older" },
      });
      fireEvent.click(screen.getByLabelText("2 messages in this conversation"));
      fireEvent.click(await screen.findByText("Older reply"));

      await waitFor(() =>
        expect(offered()).toMatchObject({
          flag: true,
          moveToJunk: false,
          notJunk: false,
        }),
      );
    });
  });
});

describe("flags", () => {
  const INBOX = { kind: "folder", folderId: "1" } as const;
  /** A list where a row stands for a conversation. */
  const CONVERSATIONS = { kind: "everything" } as const;
  const ADDING = systemHere() === "mac" ? { metaKey: true } : { ctrlKey: true };
  const REFUSED = { code: "storageUnavailable", message: "", path: null };

  /** The core answering with four rows, those named changed. */
  function answering(changed: Record<number, Partial<ListRowDto>>) {
    windowFor.mockImplementation(async (request) => {
      const built = page(request.offset, 4);
      return {
        ...built,
        rows: built.rows.map((row, at) => ({ ...row, ...changed[at] })),
      };
    });
  }

  /** The list over those rows, and what it says of the message being read. */
  async function renderFlags(
    changed: Record<number, Partial<ListRowDto>> = {},
    {
      scope = INBOX,
      flagAsked = null,
      density = "comfortable",
    }: {
      scope?: typeof INBOX | typeof CONVERSATIONS;
      flagAsked?: FlagAsked | null;
      density?: "comfortable" | "compact";
    } = {},
  ) {
    answering(changed);
    const said = vi.fn();
    const chose = vi.fn();
    let generation = 0;
    let asked = flagAsked;
    let unreadOnly = false;
    const drawn = () => (
      <I18nProvider initial="en">
        <MessageList
          scope={scope}
          density={density}
          unreadOnly={unreadOnly}
          generation={generation}
          flagAsked={asked}
          onFlagShown={said}
          onChoose={chose}
        />
      </I18nProvider>
    );
    const view = render(drawn());
    await settled();
    return {
      said,
      choice: () => chose.mock.lastCall?.[0] as Choice | null,
      /** The press over the message being read, as the window hands it down. */
      ask: (next: FlagAsked) => {
        asked = next;
        view.rerender(drawn());
      },
      /** The same mail, unread alone. */
      narrow: async () => {
        unreadOnly = true;
        view.rerender(drawn());
        await settled();
      },
      /** The core saying the index changed, and the list reading its rows again. */
      passed: (next: Record<number, Partial<ListRowDto>>) => {
        answering(next);
        generation += 1;
        view.rerender(drawn());
      },
    };
  }

  /** Whether the row, or the line of an open conversation, that shows this subject has a flag. */
  function isFlagged(subject: string) {
    const row = screen.getByText(subject).closest<HTMLElement>("[role=option]");
    if (row === null) throw new Error(`no row shows ${subject}`);
    return within(row).queryByRole("img", { name: "Flagged" }) !== null;
  }

  async function choose(subject: string, item: string) {
    fireEvent.contextMenu(screen.getByText(subject));
    fireEvent.click(await screen.findByRole("menuitem", { name: item }));
  }

  /** A write that is answered when the test says so. */
  function held() {
    let settle: { done: () => void; refuse: () => void } = {
      done: () => {},
      refuse: () => {},
    };
    const promise = new Promise<void>((done, refuse) => {
      settle = { done, refuse: () => refuse(REFUSED) };
    });
    return {
      promise,
      done: () => act(async () => settle.done()),
      refuse: () => act(async () => settle.refuse()),
    };
  }

  const one = (messageId: string) => ({ messageId, folderId: "1" });

  it.each(["comfortable", "compact"] as const)(
    "draws a flag on a flagged message and on a conversation with a flagged message in it, in a %s list",
    async (density) => {
      await renderFlags(
        { 1: { flagged: true }, 2: { othersFlagged: true } },
        { density },
      );

      expect([0, 1, 2, 3].map((at) => isFlagged(`Subject ${at}`))).toEqual([
        false,
        true,
        true,
        false,
      ]);
    },
  );

  it("flags a message from its row's menu, shown before the core has written it down", async () => {
    const write = held();
    flagging.mockReturnValue(write.promise);
    await renderFlags();

    await choose("Subject 1", "Flag");

    expect(flagging).toHaveBeenCalledWith([one("2")], true);
    expect(isFlagged("Subject 1")).toBe(true);
    await write.done();
    expect(isFlagged("Subject 1")).toBe(true);
  });

  it("takes the flag off a flagged message from its row's menu", async () => {
    await renderFlags({ 1: { flagged: true } });

    await choose("Subject 1", "Unflag");

    expect(flagging).toHaveBeenCalledWith([one("2")], false);
    expect(isFlagged("Subject 1")).toBe(false);
  });

  it("takes the flag back off a row when it could not be written down", async () => {
    flagging.mockRejectedValue(REFUSED);
    await renderFlags();

    await choose("Subject 1", "Flag");

    await waitFor(() => expect(isFlagged("Subject 1")).toBe(false));
  });

  it("keeps the flag over an answer asked for before it was written, and takes the core's word after", async () => {
    const write = held();
    flagging.mockReturnValue(write.promise);
    const { passed } = await renderFlags();
    await choose("Subject 1", "Flag");

    passed({ 3: { subject: "Asked before the write" } });
    await screen.findByText("Asked before the write");
    expect(isFlagged("Subject 1")).toBe(true);

    await write.done();
    passed({ 3: { subject: "Asked after the write" } });
    await screen.findByText("Asked after the write");
    expect(isFlagged("Subject 1")).toBe(false);
  });

  it("goes by the last press when an earlier one is refused, and back past both when both are", async () => {
    const [first, second] = [held(), held()];
    flagging.mockReturnValueOnce(first.promise);
    flagging.mockReturnValueOnce(second.promise);
    await renderFlags({ 1: { flagged: true } });

    await choose("Subject 1", "Unflag");
    await choose("Subject 1", "Flag");
    await first.refuse();
    expect(isFlagged("Subject 1")).toBe(true);
    await second.refuse();
    expect(isFlagged("Subject 1")).toBe(true);

    const [third, fourth] = [held(), held()];
    flagging.mockReturnValueOnce(third.promise);
    flagging.mockReturnValueOnce(fourth.promise);
    await choose("Subject 2", "Flag");
    await choose("Subject 2", "Unflag");
    await third.refuse();
    expect(isFlagged("Subject 2")).toBe(false);
    await fourth.refuse();
    expect(isFlagged("Subject 2")).toBe(false);
  });

  it("leaves the dot of a message as it was when only its flag is refused", async () => {
    // Read and flagged are two marks of one row, and what becomes of one says nothing of the other.
    const write = held();
    flagging.mockReturnValue(write.promise);
    await renderFlags({ 1: { unread: true } });
    await choose("Subject 1", "Flag");
    await choose("Subject 1", "Mark as read");

    await write.refuse();

    expect(isFlagged("Subject 1")).toBe(false);
    fireEvent.contextMenu(screen.getByText("Subject 1"));
    expect(
      await screen.findByRole("menuitem", { name: "Mark as unread" }),
    ).toBeTruthy();
  });

  describe("on a conversation's row", () => {
    const OLDER = { subject: "Older reply", messageId: "older", flagged: true };
    /** The first row a conversation of two, opened, its older message inside it. */
    async function opened(row: Partial<ListRowDto>) {
      conversationFor.mockResolvedValue([
        { ...page(0, 1).rows[0], ...OLDER },
        { ...page(0, 1).rows[0], subject: "Newest reply" },
      ]);
      const list = await renderFlags(
        { 0: { inConversation: 2, conversationId: "older", ...row } },
        { scope: CONVERSATIONS },
      );
      fireEvent.click(screen.getByLabelText("2 messages in this conversation"));
      await screen.findByText("Older reply");
      return list;
    }

    it("flags the message the row shows", async () => {
      await renderFlags(
        { 0: { inConversation: 2, conversationId: "older" } },
        { scope: CONVERSATIONS },
      );

      await choose("Subject 0", "Flag");

      expect(flagging).toHaveBeenCalledWith([one("1")], true);
      expect(unflagging).not.toHaveBeenCalled();
    });

    it("takes the flag off every message that marks it, their own lines and the message being read included", async () => {
      unflagging.mockResolvedValue([one("older")]);
      const { said } = await opened({ othersFlagged: true });
      expect(isFlagged("Older reply")).toBe(true);
      expect(isFlagged("Newest reply")).toBe(false);

      await choose("Subject 0", "Unflag");

      expect(unflagging).toHaveBeenCalledWith([one("1")]);
      expect(flagging).not.toHaveBeenCalled();
      expect(isFlagged("Subject 0")).toBe(false);
      await waitFor(() => expect(isFlagged("Older reply")).toBe(false));
      expect(said).toHaveBeenCalledWith(["older"], false);
    });

    it("keeps the flag put on its message while the core was still taking the others off", async () => {
      let answer: (unflagged: ChosenDto[]) => void = () => {};
      unflagging.mockReturnValue(new Promise((done) => (answer = done)));
      const { said } = await opened({ flagged: true, othersFlagged: true });
      await choose("Subject 0", "Unflag");
      await choose("Subject 0", "Flag");

      await act(async () => answer([one("older"), one("1")]));

      expect(isFlagged("Subject 0")).toBe(true);
      expect(isFlagged("Older reply")).toBe(false);
      expect(said).not.toHaveBeenCalledWith(
        expect.arrayContaining(["1"]),
        false,
      );
    });

    it("marks it again when the flags could not be taken off", async () => {
      unflagging.mockRejectedValue(REFUSED);
      await opened({ othersFlagged: true });

      await choose("Subject 0", "Unflag");

      await waitFor(() => expect(isFlagged("Subject 0")).toBe(true));
      expect(isFlagged("Older reply")).toBe(true);
    });

    it("asks the core whether the row is still marked after a message inside it is flagged or not", async () => {
      // The row shows another message, and may be marked for a third: only the core knows.
      const { ask } = await opened({ othersFlagged: true });
      answering({ 0: { inConversation: 2, conversationId: "older" } });
      fireEvent.click(screen.getByText("Older reply"));

      ask({ ...one("older"), flagged: false });

      expect(flagging).toHaveBeenCalledWith([one("older")], false);
      expect(isFlagged("Older reply")).toBe(false);
      await waitFor(() => expect(isFlagged("Subject 0")).toBe(false));
    });
  });

  describe("asked for over the message being read", () => {
    it("does each press once, on the message it names, whatever the list shows after", async () => {
      const { ask, said, narrow } = await renderFlags();
      fireEvent.click(screen.getByText("Subject 1"));
      const press = { ...one("2"), flagged: true };

      ask(press);
      ask(press);

      expect(flagging).toHaveBeenCalledTimes(1);
      expect(flagging).toHaveBeenCalledWith([one("2")], true);
      expect(isFlagged("Subject 1")).toBe(true);
      expect(said).toHaveBeenLastCalledWith(["2"], true);

      await narrow();
      expect(flagging).toHaveBeenCalledTimes(1);

      ask({ ...press });
      expect(flagging).toHaveBeenCalledTimes(2);
    });

    it("does nothing about a press made before the list was there", async () => {
      await renderFlags({}, { flagAsked: { ...one("2"), flagged: true } });

      expect(flagging).not.toHaveBeenCalled();
      expect(isFlagged("Subject 1")).toBe(false);
    });

    it("reads no page again for a message its own row shows", async () => {
      const { ask } = await renderFlags();
      const asked = windowFor.mock.calls.length;

      ask({ ...one("2"), flagged: true });
      await act(async () => {});

      expect(windowFor.mock.calls.length).toBe(asked);
    });

    it("says it is not flagged after all when it could not be written down", async () => {
      flagging.mockRejectedValue(REFUSED);
      const { ask, said } = await renderFlags();
      fireEvent.click(screen.getByText("Subject 1"));

      ask({ ...one("2"), flagged: true });

      await waitFor(() =>
        expect(said).toHaveBeenLastCalledWith(["2"], false),
      );
    });

    it("says the same of a message the list does not hold", async () => {
      flagging.mockRejectedValue(REFUSED);
      const { ask, said } = await renderFlags();

      ask({ messageId: "elsewhere", folderId: "4", flagged: true });

      await waitFor(() =>
        expect(said).toHaveBeenCalledWith(["elsewhere"], false),
      );
      expect(said.mock.calls[0]).toEqual([["elsewhere"], true]);
    });
  });

  it("says whether the message being read is flagged as it is chosen, and when that changes elsewhere", async () => {
    const { said, passed } = await renderFlags({ 1: { flagged: true } });

    fireEvent.click(screen.getByText("Subject 1"));
    await waitFor(() => expect(said).toHaveBeenLastCalledWith(["2"], true));
    fireEvent.click(screen.getByText("Subject 2"));
    await waitFor(() =>
      expect(said).toHaveBeenLastCalledWith(["3"], false),
    );

    // Another device flags it, and a pass brings that here.
    passed({ 2: { flagged: true } });
    await waitFor(() => expect(said).toHaveBeenLastCalledWith(["3"], true));
  });

  it("says a message is not flagged when it is another of its conversation that is", async () => {
    // What is said is about the message being read, and its row is marked for the whole of it.
    const { said } = await renderFlags(
      { 1: { othersFlagged: true, inConversation: 2, conversationId: "c" } },
      { scope: CONVERSATIONS },
    );

    fireEvent.click(screen.getByText("Subject 1"));

    await waitFor(() =>
      expect(said).toHaveBeenLastCalledWith(["2"], false),
    );
  });

  describe("on several selected", () => {
    function select(...rows: number[]) {
      rows.forEach((at, place) =>
        fireEvent.click(
          screen.getByText(`Subject ${at}`),
          place === 0 ? {} : ADDING,
        ),
      );
    }

    it("flags those that are not, and once all are takes every flag off", async () => {
      const { choice } = await renderFlags({ 1: { flagged: true } });
      select(1, 2, 3);
      expect(choice()).toMatchObject({ flagged: true, unflagged: true });

      await act(async () => choice()?.act({ what: "flag" }));

      expect(flagging).toHaveBeenLastCalledWith([one("3"), one("4")], true);
      expect(isFlagged("Subject 2") && isFlagged("Subject 3")).toBe(true);
      expect(choice()).toMatchObject({ flagged: true, unflagged: false });

      await act(async () => choice()?.act({ what: "flag" }));

      expect(flagging).toHaveBeenLastCalledWith(
        [one("2"), one("3"), one("4")],
        false,
      );
      expect(choice()).toMatchObject({ flagged: false, unflagged: true });
      expect(unflagging).not.toHaveBeenCalled();
    });

    it("takes the flags off whole conversations where the rows stand for them", async () => {
      const { choice } = await renderFlags(
        { 1: { othersFlagged: true }, 2: { flagged: true } },
        { scope: CONVERSATIONS },
      );
      select(1, 2);

      await act(async () => choice()?.act({ what: "flag" }));

      expect(unflagging).toHaveBeenCalledWith([one("2"), one("3")]);
      expect(flagging).not.toHaveBeenCalled();
      expect(isFlagged("Subject 1") || isFlagged("Subject 2")).toBe(false);
    });

    it("takes them off the lines of an open conversation among them", async () => {
      unflagging.mockResolvedValue([one("older"), one("2")]);
      conversationFor.mockResolvedValue([
        {
          ...page(0, 1).rows[0],
          messageId: "older",
          subject: "Older reply",
          flagged: true,
        },
        { ...page(0, 1).rows[0], subject: "Newest reply" },
      ]);
      const { choice } = await renderFlags(
        {
          0: { inConversation: 2, conversationId: "c", othersFlagged: true },
          1: { flagged: true },
        },
        { scope: CONVERSATIONS },
      );
      fireEvent.click(screen.getByLabelText("2 messages in this conversation"));
      await screen.findByText("Older reply");
      select(0, 1);

      await act(async () => choice()?.act({ what: "flag" }));

      expect(unflagging).toHaveBeenCalledWith([one("1"), one("2")]);
      expect(isFlagged("Older reply")).toBe(false);
    });

    it("shows them as they were when the press is refused, and says why", async () => {
      flagging.mockRejectedValue(REFUSED);
      const { choice } = await renderFlags();
      select(1, 2);

      await act(async () => choice()?.act({ what: "flag" }).catch(() => {}));

      expect(isFlagged("Subject 1") || isFlagged("Subject 2")).toBe(false);
      expect(choice()).toMatchObject({
        flagged: false,
        unflagged: true,
        refused: { code: "storageUnavailable" },
      });
    });

    it("flags all of them from the menu of one, whatever that one is", async () => {
      await renderFlags({ 1: { flagged: true } });
      select(1, 2);

      await choose("Subject 1", "Flag");

      await waitFor(() =>
        expect(flagging).toHaveBeenCalledWith([one("3")], true),
      );
    });
  });

  describe("from the menu bar", () => {
    const offered = () => menuOffers.mock.lastCall?.[0];

    it("flags the message being read, and then offers to take the flag off", async () => {
      await renderFlags();
      fireEvent.click(screen.getByText("Subject 1"));
      await waitFor(() =>
        expect(offered()).toMatchObject({ flag: true, unflag: false }),
      );

      act(() => chooseInTheMenu({ item: "flag" }));

      expect(flagging).toHaveBeenCalledWith([one("2")], true);
      await waitFor(() =>
        expect(offered()).toMatchObject({ flag: false, unflag: true }),
      );
      act(() => chooseInTheMenu({ item: "flag" }));
      expect(flagging).toHaveBeenCalledTimes(1);

      act(() => chooseInTheMenu({ item: "unflag" }));
      expect(flagging).toHaveBeenLastCalledWith([one("2")], false);
    });

    it("goes by the message being read alone, whatever its conversation's row is marked for", async () => {
      await renderFlags(
        { 1: { othersFlagged: true, inConversation: 2, conversationId: "c" } },
        { scope: CONVERSATIONS },
      );
      fireEvent.click(screen.getByText("Subject 1"));
      await waitFor(() =>
        expect(offered()).toMatchObject({ flag: true, unflag: false }),
      );

      act(() => chooseInTheMenu({ item: "flag" }));

      expect(flagging).toHaveBeenCalledWith([one("2")], true);
    });

    it("marks a message read inside an open conversation, and files nothing there", async () => {
      conversationFor.mockResolvedValue([
        { ...page(0, 1).rows[0], messageId: "older", subject: "Older reply" },
        { ...page(0, 1).rows[0], subject: "Newest reply" },
      ]);
      await renderFlags(
        { 0: { inConversation: 2, conversationId: "older" } },
        { scope: CONVERSATIONS },
      );
      fireEvent.click(screen.getByLabelText("2 messages in this conversation"));
      fireEvent.click(await screen.findByText("Older reply"));

      await waitFor(() =>
        expect(offered()).toMatchObject({
          archive: false,
          moveToTrash: false,
          deleteForGood: false,
          places: [],
          markUnread: true,
          flag: true,
        }),
      );
      act(() => chooseInTheMenu({ item: "flag" }));

      expect(flagging).toHaveBeenCalledWith([one("older")], true);
      expect(isFlagged("Older reply")).toBe(true);
    });

    it("flags all that are selected, and only what the press changes is offered", async () => {
      await renderFlags({ 1: { flagged: true }, 2: { flagged: true } });
      fireEvent.click(screen.getByText("Subject 1"));
      fireEvent.click(screen.getByText("Subject 2"), ADDING);
      await waitFor(() =>
        expect(offered()).toMatchObject({ flag: false, unflag: true }),
      );

      act(() => chooseInTheMenu({ item: "unflag" }));

      await waitFor(() =>
        expect(flagging).toHaveBeenCalledWith([one("2"), one("3")], false),
      );
    });
  });
});
