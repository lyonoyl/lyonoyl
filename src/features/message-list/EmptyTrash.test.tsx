import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { I18nProvider, useI18n } from "@/shared/i18n";
import type { ChosenDto } from "@/shared/ipc/generated/ChosenDto";

import { EmptyTrash } from "./EmptyTrash";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return {
    ...actual,
    emptyFolder: vi.fn(),
    emptyingTakes: vi.fn(),
  };
});

const { emptyFolder, emptyingTakes } = await import("@/shared/ipc/client");
const emptying = vi.mocked(emptyFolder);
const counting = vi.mocked(emptyingTakes);

/** What emptying the trash threw away, as the core answers: each message with its folder. */
const THROWN: ChosenDto[] = [
  { messageId: "1", folderId: "7" },
  { messageId: "2", folderId: "7" },
  { messageId: "3", folderId: "7" },
];

function Harness({
  folderId,
  generation,
  onEmptied,
}: {
  folderId: string;
  generation: number;
  onEmptied: (emptied: ChosenDto[]) => void;
}) {
  const { t } = useI18n();
  return (
    <EmptyTrash
      folderId={folderId}
      generation={generation}
      onEmptied={onEmptied}
      t={t}
    />
  );
}

/** The panel over trash "7", with the core counting `takes` there, or refusing to count it. */
function show(takes: number | "refused", onEmptied = vi.fn()) {
  if (takes === "refused") counting.mockRejectedValue(new Error("refused"));
  else counting.mockResolvedValue(takes);
  let generation = 0;
  let folderId = "7";
  const drawn = () => (
    <I18nProvider initial="en">
      <Harness
        folderId={folderId}
        generation={generation}
        onEmptied={onEmptied}
      />
    </I18nProvider>
  );
  const view = render(drawn());
  return {
    onEmptied,
    /** The list reads itself again, as it does when mail changes and once the trash is emptied. */
    readAgain: () => {
      generation += 1;
      view.rerender(drawn());
    },
    /** Another account's trash opened in its place. */
    openTrash: (other: string) => {
      folderId = other;
      view.rerender(drawn());
    },
  };
}

/** The offer, once the core has counted the trash. */
async function offered() {
  return screen.findByRole("button", { name: "Empty the trash" });
}

beforeEach(() => {
  emptying.mockReset();
  emptying.mockResolvedValue(THROWN);
  counting.mockReset();
});

describe("emptying the trash", () => {
  it("says nothing at all about a trash emptying would take nothing from", async () => {
    show(0);
    await waitFor(() => expect(counting).toHaveBeenCalledWith("7"));
    await act(async () => {});

    expect(screen.queryByRole("button", { name: /empty/i })).toBeNull();
  });

  it("asks before it does it, and says how many", async () => {
    // There is no way back from this: what is queued is one permanent deletion per message, and
    // the trash is exactly where the way back used to be.
    show(3);

    expect(await screen.findByText("The trash holds 3 messages")).toBeTruthy();
    fireEvent.click(await offered());

    expect(
      screen.getByText("Delete 3 messages for good? There is no way back"),
    ).toBeTruthy();
    expect(
      emptying,
      "asked for before anybody answered",
    ).not.toHaveBeenCalled();
  });

  it("speaks of one message as one", async () => {
    show(1);

    expect(await screen.findByText("The trash holds one message")).toBeTruthy();
    fireEvent.click(await offered());

    expect(
      screen.getByText("Delete one message for good? There is no way back"),
    ).toBeTruthy();
  });

  it("leaves them alone when that is the answer", async () => {
    show(3);
    fireEvent.click(await offered());

    fireEvent.click(screen.getByRole("button", { name: "Keep them" }));

    expect(emptying).not.toHaveBeenCalled();
    expect(screen.getByText("The trash holds 3 messages")).toBeTruthy();
  });

  it("empties it once, and hands over what it threw away for the list to take out", async () => {
    const { onEmptied } = show(3);
    fireEvent.click(await offered());
    const forGood = screen.getByRole("button", { name: "Delete them for good" });

    fireEvent.click(forGood);
    fireEvent.click(forGood);

    await waitFor(() => expect(onEmptied).toHaveBeenCalledWith(THROWN));
    expect(emptying).toHaveBeenCalledOnce();
    expect(emptying).toHaveBeenCalledWith("7");
    expect(onEmptied).toHaveBeenCalledOnce();
  });

  it("stays where it was when nothing could be queued", async () => {
    // Nothing was asked for and nothing changes on screen, which is the honest answer to "it did
    // not happen" -- and the offer is still there to press again.
    emptying.mockRejectedValue({ code: "internal", message: "", path: null });
    const { onEmptied } = show(3);
    fireEvent.click(await offered());

    fireEvent.click(
      screen.getByRole("button", { name: "Delete them for good" }),
    );

    await waitFor(() => expect(emptying).toHaveBeenCalled());
    await act(async () => {});
    expect(onEmptied).not.toHaveBeenCalled();
    expect(
      screen.getByRole("button", { name: "Delete them for good" }),
    ).toBeTruthy();
  });
});

describe("how many the trash holds", () => {
  it("is what emptying takes, as the core counts it, not what the list shows", async () => {
    // Under a filter of unread mail the list shows part of the trash, and mail deleted a moment
    // ago stays in it, faint, until its server answers: neither is what emptying takes.
    show(40);

    expect(await screen.findByText("The trash holds 40 messages")).toBeTruthy();
    expect(counting).toHaveBeenCalledWith("7");
  });

  it("is counted again each time the list reads itself", async () => {
    const { readAgain } = show(4);
    expect(await screen.findByText("The trash holds 4 messages")).toBeTruthy();

    counting.mockResolvedValue(6);
    readAgain();

    expect(await screen.findByText("The trash holds 6 messages")).toBeTruthy();
  });

  it("takes the offer away once the trash it counted has been emptied", async () => {
    // Emptied, the trash still shows its mail on the way out until the server answers; the core
    // counts none of it, and the offer goes at once rather than offering to empty it again.
    const { readAgain } = show(5);
    fireEvent.click(await offered());
    fireEvent.click(screen.getByRole("button", { name: "Delete them for good" }));
    await waitFor(() => expect(emptying).toHaveBeenCalledOnce());

    counting.mockResolvedValue(0);
    readAgain();

    await waitFor(() =>
      expect(screen.queryByText(/^The trash holds|^Delete 5/)).toBeNull(),
    );
  });

  it("makes no offer it cannot count", async () => {
    show("refused");
    await waitFor(() => expect(counting).toHaveBeenCalled());
    await act(async () => {});

    expect(screen.queryByRole("button", { name: /empty/i })).toBeNull();
  });

  it("keeps the count it had when counting again fails", async () => {
    const { readAgain } = show(3);
    expect(await screen.findByText("The trash holds 3 messages")).toBeTruthy();

    counting.mockRejectedValue(new Error("refused"));
    readAgain();
    await waitFor(() => expect(counting).toHaveBeenCalledTimes(2));
    await act(async () => {});

    expect(screen.getByText("The trash holds 3 messages")).toBeTruthy();
  });

  it("never names one trash's count over another", async () => {
    // Opened on another account's trash, the count of the one before is no answer: nothing is
    // offered until this one is counted.
    const { openTrash } = show(3);
    expect(await screen.findByText("The trash holds 3 messages")).toBeTruthy();
    counting.mockImplementation(() => new Promise<number>(() => {}));

    openTrash("8");

    expect(screen.queryByText(/^The trash holds/)).toBeNull();
    expect(counting).toHaveBeenLastCalledWith("8");
  });
});
