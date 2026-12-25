import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { ListRowDto } from "@/shared/ipc/generated/ListRowDto";
import type { ViewWindowDto } from "@/shared/ipc/generated/ViewWindowDto";
import {
  useMessageWindows,
  type FiledOut,
  type Shown,
} from "./useMessageWindows";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return { ...actual, getViewWindow: vi.fn(), getConversation: vi.fn() };
});

const { getViewWindow, getConversation } = await import("@/shared/ipc/client");
const windowFor = vi.mocked(getViewWindow);
const conversationFor = vi.mocked(getConversation);

function windowOf(label: string, total: number): ViewWindowDto {
  return {
    rows: [
      {
        inConversation: 1,
        conversationId: null,
        messageId: "1",
        folderId: "1",
        stopped: null,
        subject: label,
        sender: null,
        preview: null,
        receivedAt: 1_700_000_000,
        unread: false,
        flagged: false,
        othersFlagged: false,
        leaving: false,
        arriving: false,
      },
    ],
    total,
    viewEpoch: "1",
    notAnswering: [],
  };
}

beforeEach(() => {
  windowFor.mockReset();
  conversationFor.mockReset();
});

describe("useMessageWindows", () => {
  it("shows the rows of the folder that was asked for", async () => {
    windowFor.mockResolvedValue(windowOf("inbox", 1));
    const { result } = renderHook(() =>
      useMessageWindows({
        scope: { kind: "folder", folderId: "1" },
        unreadOnly: false,
      }),
    );

    await waitFor(() => expect(result.current.status).toBe("ready"));
    expect(result.current.rowAt(0)?.subject).toBe("inbox");
    expect(result.current.total).toBe(1);
  });

  it("asks again when the words being looked for change", async () => {
    // Every search shares one key, so that typing does not remount the list and take the scroll
    // position with it. The words still have to reach the question: read off that key, the list
    // answered whatever settled first and then held it until the box was emptied.
    windowFor.mockImplementation((request) =>
      Promise.resolve(
        windowOf(
          request.scope.kind === "looking"
            ? request.scope.typed
            : "not a search",
          1,
        ),
      ),
    );

    const { result, rerender } = renderHook(
      ({ typed }: { typed: string }) =>
        useMessageWindows({
          scope: { kind: "looking", typed },
          unreadOnly: false,
        }),
      { initialProps: { typed: "quarter" } },
    );

    await waitFor(() =>
      expect(result.current.rowAt(0)?.subject).toBe("quarter"),
    );

    rerender({ typed: "quarterly" });

    await waitFor(() =>
      expect(result.current.rowAt(0)?.subject).toBe("quarterly"),
    );
    expect(windowFor).toHaveBeenLastCalledWith(
      expect.objectContaining({
        scope: { kind: "looking", typed: "quarterly" },
      }),
    );
  });

  it("discards an answer that arrives after the folder changed", async () => {
    // The first folder answers slowly, the second immediately.
    let releaseSlow: (value: ViewWindowDto) => void = () => {};
    windowFor.mockImplementationOnce(
      () =>
        new Promise<ViewWindowDto>((resolve) => {
          releaseSlow = resolve;
        }),
    );
    windowFor.mockResolvedValue(windowOf("archive", 2));

    const { result, rerender } = renderHook(
      ({ folderId }) =>
        useMessageWindows({
          scope: { kind: "folder", folderId },
          unreadOnly: false,
        }),
      { initialProps: { folderId: "1" } },
    );

    rerender({ folderId: "2" });
    await waitFor(() => expect(result.current.total).toBe(2));

    await act(async () => {
      releaseSlow(windowOf("inbox", 999));
    });

    expect(result.current.rowAt(0)?.subject).toBe("archive");
    expect(result.current.total).toBe(2);
  });

  it("asks once for a page even when the same range is requested repeatedly", async () => {
    windowFor.mockResolvedValue(windowOf("inbox", 500));
    const { result } = renderHook(() =>
      useMessageWindows({
        scope: { kind: "folder", folderId: "1" },
        unreadOnly: false,
      }),
    );
    await waitFor(() => expect(result.current.status).toBe("ready"));
    windowFor.mockClear();

    act(() => {
      result.current.requestRange(0, 40);
      result.current.requestRange(10, 50);
    });

    expect(windowFor).not.toHaveBeenCalled();
  });

  it("reports a failure instead of pretending the folder is empty", async () => {
    windowFor.mockRejectedValue({
      code: "storageUnavailable",
      message: "",
      path: null,
    });
    const { result } = renderHook(() =>
      useMessageWindows({
        scope: { kind: "folder", folderId: "1" },
        unreadOnly: false,
      }),
    );

    await waitFor(() => expect(result.current.status).toBe("failed"));
    expect(result.current.error?.code).toBe("storageUnavailable");
  });

  describe("marks shown ahead of the core", () => {
    const [ROW] = windowOf("Lunch", 2).rows as [ListRowDto];

    /** A list of messages 1 and 2, as the core has them: neither flagged, unless said. */
    async function list() {
      const core = { flagged: false };
      const answer = () => ({
        ...windowOf("Lunch", 2),
        rows: [
          { ...ROW, ...core },
          { ...ROW, messageId: "2" },
        ],
      });
      windowFor.mockImplementation(async () => answer());
      const { result, rerender } = renderHook(
        ({ folderId }) =>
          useMessageWindows({
            scope: { kind: "folder", folderId },
            unreadOnly: false,
          }),
        { initialProps: { folderId: "1" } },
      );
      await waitFor(() => expect(result.current.status).toBe("ready"));
      return {
        core,
        answer,
        windows: () => result.current,
        flagged: () => result.current.rowAt(0)?.flagged,
        press: (messageId: string, flagged: boolean) => {
          let shown!: Shown;
          act(() => {
            shown = result.current.showMarks([messageId], { flagged });
          });
          return shown;
        },
        reread: () => act(async () => result.current.reread()),
        goTo: (folderId: string) => act(async () => rerender({ folderId })),
      };
    }

    // Flagged, unflagged and flagged again, each refused in turn: what shows is the last of them
    // still standing, and what the core said once none is.
    it.each([
      { refused: [0, 1, 2], shows: [true, true, false] },
      { refused: [2, 1, 0], shows: [false, true, false] },
      { refused: [1, 0, 2], shows: [true, true, false] },
    ])("go back past presses refused in the order $refused", async (one) => {
      const { press, flagged } = await list();
      const presses = [press("1", true), press("1", false), press("1", true)];

      const shown = one.refused.map((at) => {
        act(() => presses[at]?.refused());
        return flagged();
      });

      expect(shown).toEqual(one.shows);
    });

    it("are laid over an answer on its way as the press was written down, and over none asked for after", async () => {
      const { answer, press, flagged, reread } = await list();
      const shown = press("1", true);
      let arrive: () => void = () => {};
      windowFor.mockImplementationOnce(
        () => new Promise((done) => (arrive = () => done(answer()))),
      );

      await reread();
      act(() => shown.written());
      await act(async () => arrive());
      expect(flagged()).toBe(true);

      // Taken off since on another device, say.
      await reread();
      expect(flagged()).toBe(false);
    });

    it("give way to the core's word on a press refused, whatever it is by then", async () => {
      const { core, press, flagged, reread } = await list();
      const shown = press("1", false);
      core.flagged = true;
      await reread();
      expect(flagged()).toBe(false);

      act(() => shown.refused());

      expect(flagged()).toBe(true);
    });

    it("are laid over nothing in another folder, whose copy of the message is another", async () => {
      const { press, flagged, goTo } = await list();
      press("1", true);

      await goTo("2");

      expect(flagged()).toBe(false);
    });

    it("leave every other row the one it was, and a row put back the one it had been", async () => {
      // A row is drawn again only when it is another object.
      const { windows, press } = await list();
      const before = [windows().rowAt(0), windows().rowAt(1)];

      const shown = press("1", true);
      const marked = windows().rowAt(0);
      expect(marked).not.toBe(before[0]);
      expect(windows().rowAt(1)).toBe(before[1]);

      press("2", true);
      expect(windows().rowAt(0)).toBe(marked);

      act(() => shown.refused());
      expect(windows().rowAt(0)).toBe(before[0]);
    });

    it("are laid over the messages of a conversation too, still on their way or remembered closed", async () => {
      const lines = () => windows().opened.get("c");
      let arrive: (rows: ListRowDto[]) => void = () => {};
      conversationFor.mockReturnValue(new Promise((done) => (arrive = done)));
      const { windows, press } = await list();
      const toggle = () => act(() => windows().toggleConversation("c", "1"));

      toggle();
      press("7", true);
      await act(async () => arrive([{ ...ROW, messageId: "7" }]));
      expect(lines()?.[0]?.flagged).toBe(true);

      toggle();
      press("7", false);
      toggle();
      expect(lines()?.[0]?.flagged).toBe(false);
      expect(conversationFor).toHaveBeenCalledTimes(1);
    });
  });

  describe("a press of several", () => {
    /** Rows numbered from one, a page of them at a time, the way the core answers. */
    function rows(offset: number, total: number, stopped: string[] = []) {
      return {
        rows: Array.from(
          { length: Math.max(0, Math.min(100, total - offset)) },
          (_, position) => {
            const messageId = `${offset + position + 1}`;
            return {
              ...windowOf("", total).rows[0]!,
              messageId,
              subject: `Subject ${offset + position}`,
              stopped: stopped.includes(messageId)
                ? ("nowhereToKeepDeletedMail" as const)
                : null,
            };
          },
        ),
        total,
        viewEpoch: "1",
        notAnswering: [],
      };
    }

    function windows() {
      return renderHook(() =>
        useMessageWindows({
          scope: { kind: "folder", folderId: "1" },
          unreadOnly: false,
        }),
      );
    }

    it("takes every message of a press out at once, and puts them back at once", async () => {
      windowFor.mockImplementation(async (request) => rows(request.offset, 6));
      const { result } = windows();
      await waitFor(() => expect(result.current.total).toBe(6));

      act(() => result.current.showGone(["2", "4"]));

      expect(result.current.total).toBe(4);
      expect(result.current.rowAt(1)?.messageId).toBe("3");
      expect(result.current.isGone("4")).toBe(true);
      expect(result.current.isGone("3")).toBe(false);

      act(() => result.current.showBack(["2", "4"]));

      expect(result.current.total).toBe(6);
      expect(result.current.rowAt(1)?.messageId).toBe("2");
    });

    it("finds where each of a press's messages is shown in one look, and only the copy in its folder", async () => {
      windowFor.mockImplementation(async (request) => rows(request.offset, 6));
      const { result } = windows();
      await waitFor(() => expect(result.current.total).toBe(6));
      act(() => result.current.showGone(["1"]));

      const found = result.current.positionsOf([
        { messageId: "3", folderId: "1" },
        { messageId: "5" },
        { messageId: "6", folderId: "9" },
        { messageId: "nowhere" },
      ]);

      expect([...found]).toEqual([
        ["3", 1],
        ["5", 3],
      ]);
    });

    it("asks for the page a row is kept in once rows above it have been taken out", async () => {
      // Shown at the top after a press of a hundred, the row is the hundred and first the core
      // holds: asked for by where it is shown, its page would be the one already held, and it
      // would stay a placeholder for ever.
      windowFor.mockImplementation(async (request) =>
        rows(request.offset, 250),
      );
      const { result } = windows();
      await waitFor(() => expect(result.current.total).toBe(250));
      act(() =>
        result.current.showGone(
          Array.from({ length: 100 }, (_, at) => `${at + 1}`),
        ),
      );
      windowFor.mockClear();

      act(() => result.current.requestRange(0, 10));

      await waitFor(() =>
        expect(result.current.rowAt(0)?.messageId).toBe("101"),
      );
      expect(windowFor.mock.calls.map(([asked]) => asked.offset)).toEqual([
        100,
      ]);
    });

    it("shows a message again once the filing it left with comes back stopped, with why", async () => {
      // Kept out of the list, the row that says why and offers to try again is a filing that failed
      // where nobody can see it.
      windowFor.mockImplementation(async (request) => rows(request.offset, 3));
      const { result } = windows();
      await waitFor(() => expect(result.current.total).toBe(3));
      act(() => result.current.showGone(["2"]));
      expect(result.current.total).toBe(2);

      windowFor.mockImplementation(async (request) =>
        rows(request.offset, 3, ["2"]),
      );
      act(() => result.current.reread());

      await waitFor(() => expect(result.current.total).toBe(3));
      expect(result.current.rowAt(1)?.stopped).toBe("nowhereToKeepDeletedMail");
      expect(result.current.isGone("2")).toBe(false);
    });

    it("keeps a message out while the filing it left with is still on its way", async () => {
      windowFor.mockImplementation(async (request) => rows(request.offset, 3));
      const { result } = windows();
      await waitFor(() => expect(result.current.total).toBe(3));
      act(() => result.current.showGone(["2"]));

      act(() => result.current.reread());

      await waitFor(() => expect(windowFor).toHaveBeenCalledTimes(2));
      expect(result.current.total).toBe(2);
      expect(result.current.isGone("2")).toBe(true);
    });

    describe("reaching past the pages read", () => {
      /**
       * The same rows, those named on their way out -- a press is written down before the list is
       * told of it -- and each in the folder `folderOf` puts it in.
       */
      function onTheirWay(
        offset: number,
        total: number,
        leaving: readonly string[],
        { stopped = [], folderOf = () => "1" }: {
          stopped?: string[];
          folderOf?: (messageId: string) => string;
        } = {},
      ) {
        const answer = rows(offset, total, stopped);
        return {
          ...answer,
          rows: answer.rows.map((row) => ({
            ...row,
            leaving: leaving.includes(row.messageId),
            folderId: folderOf(row.messageId),
          })),
        };
      }

      /** Message 150 of 250, filed from folder 1 while only the first page is read. */
      const FILED = [{ messageId: "150", folderId: "1" }];

      it("takes out a message filed before its page was read, once the page is read with it on its way", async () => {
        windowFor.mockImplementation(async (request) =>
          onTheirWay(request.offset, 250, ["150"]),
        );
        const { result } = windows();
        await waitFor(() => expect(result.current.total).toBe(250));

        act(() => result.current.showGoneWhenRead(FILED));
        // No page holds it, so there is nothing yet to close up over.
        expect(result.current.total).toBe(250);
        act(() => result.current.requestRange(100, 160));

        await waitFor(() => expect(result.current.total).toBe(249));
        expect(result.current.isGone("150")).toBe(true);
        expect(result.current.rowAt(148)?.messageId).toBe("149");
        expect(result.current.rowAt(149)?.messageId).toBe("151");
      });

      it("takes out everything an emptied folder held, a page at a time, as the top of the list asks for the next", async () => {
        // The trash emptied with one page of it read: what is shown at the top is the next page,
        // which goes as it is read, until nothing is left -- rather than drawn faint until the
        // server has answered for every message in it.
        const all = Array.from({ length: 250 }, (_, at) => `${at + 1}`);
        let written = false;
        windowFor.mockImplementation(async (request) =>
          onTheirWay(request.offset, 250, written ? all : []),
        );
        const { result } = windows();
        await waitFor(() => expect(result.current.total).toBe(250));

        written = true;
        act(() => {
          result.current.showGone(all.slice(0, 100));
          result.current.showGoneWhenRead(
            all.slice(100).map((messageId) => ({ messageId, folderId: "1" })),
          );
        });
        expect(result.current.total).toBe(150);

        act(() => result.current.requestRange(0, 10));
        await waitFor(() => expect(result.current.total).toBe(50));
        act(() => result.current.requestRange(0, 10));
        await waitFor(() => expect(result.current.total).toBe(0));
      });

      it("shows a message read with nothing on its way, which came back by another way, and lets it be after", async () => {
        // The press is written before the list hears of it, so a row read without it on its way
        // has nothing of this press waiting: it came back from another device, say.
        windowFor.mockImplementation(async (request) =>
          onTheirWay(request.offset, 250, []),
        );
        const { result } = windows();
        await waitFor(() => expect(result.current.total).toBe(250));
        act(() => result.current.showGoneWhenRead(FILED));

        act(() => result.current.requestRange(100, 160));
        await waitFor(() =>
          expect(result.current.rowAt(149)?.messageId).toBe("150"),
        );
        expect(result.current.total).toBe(250);

        // Filed away again later, it is the next press's to take out, not this one's.
        windowFor.mockImplementation(async (request) =>
          onTheirWay(request.offset, 250, ["150"]),
        );
        act(() => result.current.reread());
        await waitFor(() =>
          expect(result.current.rowAt(149)?.leaving).toBe(true),
        );
        expect(result.current.total).toBe(250);
      });

      it("shows a message that came back stopped, with why", async () => {
        windowFor.mockImplementation(async (request) =>
          onTheirWay(request.offset, 250, ["150"], { stopped: ["150"] }),
        );
        const { result } = windows();
        await waitFor(() => expect(result.current.total).toBe(250));
        act(() => result.current.showGoneWhenRead(FILED));

        act(() => result.current.requestRange(100, 160));

        await waitFor(() =>
          expect(result.current.rowAt(149)?.stopped).toBe(
            "nowhereToKeepDeletedMail",
          ),
        );
        expect(result.current.total).toBe(250);
      });

      it("leaves the same message where it sits in another folder", async () => {
        // One message in two folders is two rows, and a press moved the copy it was asked about.
        windowFor.mockImplementation(async (request) =>
          onTheirWay(request.offset, 250, ["150"], {
            folderOf: (messageId) => (messageId === "150" ? "2" : "1"),
          }),
        );
        const { result } = windows();
        await waitFor(() => expect(result.current.total).toBe(250));
        act(() => result.current.showGoneWhenRead(FILED));

        act(() => result.current.requestRange(100, 160));

        await waitFor(() =>
          expect(result.current.rowAt(149)?.messageId).toBe("150"),
        );
        expect(result.current.total).toBe(250);
      });

      it("shows a message put back before its page was read", async () => {
        windowFor.mockImplementation(async (request) =>
          onTheirWay(request.offset, 250, ["150"]),
        );
        const { result } = windows();
        await waitFor(() => expect(result.current.total).toBe(250));
        act(() => result.current.showGoneWhenRead(FILED));

        act(() => result.current.showBack(["150"]));
        act(() => result.current.requestRange(100, 160));

        await waitFor(() =>
          expect(result.current.rowAt(149)?.messageId).toBe("150"),
        );
        expect(result.current.total).toBe(250);
      });

      it("counts a message already taken out once", async () => {
        windowFor.mockImplementation(async (request) =>
          onTheirWay(request.offset, 250, ["5"]),
        );
        const { result } = windows();
        await waitFor(() => expect(result.current.total).toBe(250));
        act(() => result.current.showGone(["5"]));

        act(() =>
          result.current.showGoneWhenRead([{ messageId: "5", folderId: "1" }]),
        );
        // Read again, and told apart from the read before by the first row's subject.
        windowFor.mockImplementation(async (request) => {
          const answer = onTheirWay(request.offset, 250, ["5"]);
          return {
            ...answer,
            rows: answer.rows.map((row, at) =>
              at === 0 ? { ...row, subject: "read again" } : row,
            ),
          };
        });
        act(() => result.current.reread());

        await waitFor(() =>
          expect(result.current.rowAt(0)?.subject).toBe("read again"),
        );
        expect(result.current.total).toBe(249);
        expect(result.current.rowAt(4)?.messageId).toBe("6");
      });

      it("keeps taking it out once the list shows something else, while it is read on its way", async () => {
        // Unread mail alone, then all of it again: the person filed it away, and no view of the
        // folder shows it back to them until the server has answered.
        windowFor.mockImplementation(async (request) =>
          onTheirWay(request.offset, 250, ["150"]),
        );
        const { result, rerender } = renderHook(
          ({ unreadOnly }: { unreadOnly: boolean }) =>
            useMessageWindows({
              scope: { kind: "folder", folderId: "1" },
              unreadOnly,
            }),
          { initialProps: { unreadOnly: false } },
        );
        await waitFor(() => expect(result.current.total).toBe(250));
        act(() => result.current.showGoneWhenRead(FILED));

        rerender({ unreadOnly: true });
        await waitFor(() => expect(windowFor).toHaveBeenCalledTimes(2));
        act(() => result.current.requestRange(100, 160));

        await waitFor(() => expect(result.current.total).toBe(249));
        expect(result.current.rowAt(149)?.messageId).toBe("151");
      });

      it("leaves a row it slides out itself to the slide, when its page is read again meanwhile", async () => {
        // The index changes as the press is written down, and the page is read again while the row
        // slides: taken out then, the row would vanish halfway through.
        let leaving: string[] = [];
        windowFor.mockImplementation(async (request) =>
          onTheirWay(request.offset, 250, leaving),
        );
        const { result } = windows();
        await waitFor(() => expect(result.current.total).toBe(250));

        leaving = ["5"];
        act(() =>
          result.current.showGoneWhenRead(
            [{ messageId: "5", folderId: "1" }],
            ["5"],
          ),
        );
        act(() => result.current.reread());

        await waitFor(() =>
          expect(result.current.rowAt(4)?.leaving).toBe(true),
        );
        expect(result.current.total).toBe(250);
        act(() => result.current.showGone(["5"]));
        expect(result.current.total).toBe(249);
      });

      it("takes out a row whose slide a change of view cut short, once the new view reads it", async () => {
        // The view changed while the row slid: the slide is dropped with the old view, and the
        // press still stands.
        let leaving: string[] = [];
        windowFor.mockImplementation(async (request) =>
          onTheirWay(request.offset, 250, leaving),
        );
        const { result, rerender } = renderHook(
          ({ unreadOnly }: { unreadOnly: boolean }) =>
            useMessageWindows({
              scope: { kind: "folder", folderId: "1" },
              unreadOnly,
            }),
          { initialProps: { unreadOnly: false } },
        );
        await waitFor(() => expect(result.current.total).toBe(250));

        leaving = ["5"];
        act(() =>
          result.current.showGoneWhenRead(
            [{ messageId: "5", folderId: "1" }],
            ["5"],
          ),
        );
        rerender({ unreadOnly: true });

        await waitFor(() => expect(result.current.isGone("5")).toBe(true));
        expect(result.current.rowAt(4)?.messageId).toBe("6");
      });

      it("takes out a row it slid out that new mail moved onto a page read later", async () => {
        // Message 100 slid out from the foot of the first page, and a new message at the top moved
        // every row down by one: read on the second page, still on its way out, it goes there too.
        let arrived = false;
        windowFor.mockImplementation(async (request) =>
          arrived
            ? {
                ...onTheirWay(request.offset - 1, 251, ["100"]),
                viewEpoch: "2",
              }
            : onTheirWay(request.offset, 250, []),
        );
        const { result } = windows();
        await waitFor(() => expect(result.current.total).toBe(250));
        act(() => {
          result.current.showGoneWhenRead(
            [{ messageId: "100", folderId: "1" }],
            ["100"],
          );
          result.current.showGone(["100"]);
        });

        arrived = true;
        act(() => result.current.reread());
        await waitFor(() =>
          expect(result.current.rowAt(0)?.messageId).toBe("0"),
        );
        act(() => result.current.requestRange(100, 160));

        await waitFor(() => expect(result.current.isGone("100")).toBe(true));
        expect(result.current.rowAt(100)?.messageId).toBe("101");
      });

      it("takes out a row put back while it slid, once it is filed again from elsewhere", async () => {
        // Taken back halfway through its slide, then filed from the reader with no slide here.
        let leaving: string[] = [];
        windowFor.mockImplementation(async (request) =>
          onTheirWay(request.offset, 250, leaving),
        );
        const { result } = windows();
        await waitFor(() => expect(result.current.total).toBe(250));
        const filed = [{ messageId: "5", folderId: "1" }];
        act(() => {
          result.current.showGoneWhenRead(filed, ["5"]);
          result.current.showBack(["5"]);
          result.current.showGoneWhenRead(filed);
        });

        leaving = ["5"];
        act(() => result.current.reread());

        await waitFor(() => expect(result.current.total).toBe(249));
        expect(result.current.isGone("5")).toBe(true);
      });

      it("takes it out of a list made later, from what the window keeps above the lists", async () => {
        // The trash emptied, the inbox opened, the trash opened again before the server has
        // answered: a new list, which reads the rows still on their way out.
        windowFor.mockImplementation(async (request) =>
          onTheirWay(request.offset, 250, ["150"]),
        );
        const filedOut: FiledOut = new Map();
        const scope = { kind: "folder" as const, folderId: "1" };
        const before = renderHook(() =>
          useMessageWindows({ scope, unreadOnly: false }, null, filedOut),
        );
        await waitFor(() => expect(before.result.current.total).toBe(250));
        act(() => before.result.current.showGoneWhenRead(FILED));
        act(() => before.result.current.requestRange(100, 160));
        await waitFor(() => expect(before.result.current.total).toBe(249));
        before.unmount();

        const { result } = renderHook(() =>
          useMessageWindows({ scope, unreadOnly: false }, null, filedOut),
        );
        await waitFor(() => expect(result.current.total).toBe(250));
        act(() => result.current.requestRange(100, 160));

        await waitFor(() => expect(result.current.total).toBe(249));
        expect(result.current.isGone("150")).toBe(true);
      });

      it("forgets it once a list reads it with nothing on its way, for every list after", async () => {
        // Its server answered and it came back, or it never went: either way it is mail to show.
        let leaving = ["150"];
        windowFor.mockImplementation(async (request) =>
          onTheirWay(request.offset, 250, leaving),
        );
        const filedOut: FiledOut = new Map();
        const scope = { kind: "folder" as const, folderId: "1" };
        const before = renderHook(() =>
          useMessageWindows({ scope, unreadOnly: false }, null, filedOut),
        );
        await waitFor(() => expect(before.result.current.total).toBe(250));
        act(() => before.result.current.showGoneWhenRead(FILED));
        leaving = [];
        act(() => before.result.current.requestRange(100, 160));
        await waitFor(() =>
          expect(before.result.current.rowAt(149)?.messageId).toBe("150"),
        );
        before.unmount();

        leaving = ["150"];
        const { result } = renderHook(() =>
          useMessageWindows({ scope, unreadOnly: false }, null, filedOut),
        );
        await waitFor(() => expect(result.current.total).toBe(250));
        act(() => result.current.requestRange(100, 160));

        await waitFor(() =>
          expect(result.current.rowAt(149)?.messageId).toBe("150"),
        );
        expect(result.current.total).toBe(250);
      });
    });
  });
});
