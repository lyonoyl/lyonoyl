import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { I18nProvider, useI18n } from "@/shared/i18n";

import { EmptyTrash } from "./EmptyTrash";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return {
    ...actual,
    emptyFolder: vi.fn(),
    getViewWindow: vi.fn(),
  };
});

const { emptyFolder, getViewWindow } = await import("@/shared/ipc/client");
const emptying = vi.mocked(emptyFolder);
const counting = vi.mocked(getViewWindow);

function Harness({
  holds,
  unreadOnly,
  generation,
  onEmptied,
}: {
  holds: number;
  unreadOnly: boolean;
  generation: number;
  onEmptied: () => void;
}) {
  const { t } = useI18n();
  return (
    <EmptyTrash
      folderId="7"
      holds={holds}
      unreadOnly={unreadOnly}
      generation={generation}
      onEmptied={onEmptied}
      t={t}
    />
  );
}

function show(holds: number, onEmptied = vi.fn(), unreadOnly = false) {
  const drawn = (generation: number) => (
    <I18nProvider initial="en">
      <Harness
        holds={holds}
        unreadOnly={unreadOnly}
        generation={generation}
        onEmptied={onEmptied}
      />
    </I18nProvider>
  );
  const view = render(drawn(0));
  let generation = 0;
  return {
    onEmptied,
    /** The list reads itself again, as it does when mail changes and once the trash is emptied. */
    readAgain: () => {
      generation += 1;
      view.rerender(drawn(generation));
    },
  };
}

/** The whole trash, as the core counts it whatever the list shows. */
function wholeTrash(total: number) {
  counting.mockResolvedValue({ rows: [], total, viewEpoch: "1", notAnswering: [] });
}

beforeEach(() => {
  emptying.mockReset();
  emptying.mockResolvedValue(3);
  counting.mockReset();
  wholeTrash(0);
});

describe("emptying the trash", () => {
  it("says nothing at all about a trash with nothing in it", () => {
    show(0);

    expect(screen.queryByRole("button", { name: /empty/i })).toBeNull();
  });

  it("asks before it does it, and says how many", () => {
    // There is no way back from this: what is queued is one permanent deletion per message, and
    // the trash is exactly where the way back used to be.
    show(3);

    expect(screen.getByText("The trash holds 3 messages")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Empty the trash" }));

    expect(
      screen.getByText("Delete 3 messages for good? There is no way back"),
    ).toBeTruthy();
    expect(
      emptying,
      "asked for before anybody answered",
    ).not.toHaveBeenCalled();
  });

  it("leaves them alone when that is the answer", () => {
    show(3);
    fireEvent.click(screen.getByRole("button", { name: "Empty the trash" }));

    fireEvent.click(screen.getByRole("button", { name: "Keep them" }));

    expect(emptying).not.toHaveBeenCalled();
    expect(screen.getByText("The trash holds 3 messages")).toBeTruthy();
  });

  it("empties it once, and tells the list to read itself again", async () => {
    const { onEmptied } = show(3);
    fireEvent.click(screen.getByRole("button", { name: "Empty the trash" }));

    fireEvent.click(
      screen.getByRole("button", { name: "Delete them for good" }),
    );

    await waitFor(() => expect(emptying).toHaveBeenCalledWith("7"));
    await waitFor(() => expect(onEmptied).toHaveBeenCalled());
  });

  it("stays where it was when nothing could be queued", async () => {
    // Nothing was asked for and nothing changes on screen, which is the honest answer to "it did
    // not happen" -- and the offer is still there to press again.
    emptying.mockRejectedValue({ code: "internal", message: "", path: null });
    const { onEmptied } = show(3);
    fireEvent.click(screen.getByRole("button", { name: "Empty the trash" }));

    fireEvent.click(
      screen.getByRole("button", { name: "Delete them for good" }),
    );

    await waitFor(() => expect(emptying).toHaveBeenCalled());
    expect(onEmptied).not.toHaveBeenCalled();
    expect(
      screen.getByRole("button", { name: "Delete them for good" }),
    ).toBeTruthy();
  });
});

describe("emptying the trash while the list shows its unread mail alone", () => {
  it("names the whole trash, which emptying takes, rather than the unread mail the list shows", async () => {
    wholeTrash(40);
    show(3, vi.fn(), true);

    expect(await screen.findByText("The trash holds 40 messages")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Empty the trash" }));

    expect(
      screen.getByText("Delete 40 messages for good? There is no way back"),
    ).toBeTruthy();
    expect(counting).toHaveBeenCalledWith(
      expect.objectContaining({ scope: { kind: "folder", folderId: "7" }, unreadOnly: false }),
    );
  });

  it("is offered with nothing unread, while the trash holds read mail", async () => {
    wholeTrash(5);
    show(0, vi.fn(), true);

    expect(await screen.findByText("The trash holds 5 messages")).toBeTruthy();
  });

  it("says nothing of a trash with nothing in it at all", async () => {
    wholeTrash(0);
    show(0, vi.fn(), true);
    await waitFor(() => expect(counting).toHaveBeenCalled());
    await act(async () => {});

    expect(screen.queryByRole("button", { name: /empty/i })).toBeNull();
  });

  it("counts the trash again each time the list reads itself, though the unread stay as they were", async () => {
    wholeTrash(4);
    const { readAgain } = show(1, vi.fn(), true);
    expect(await screen.findByText("The trash holds 4 messages")).toBeTruthy();

    wholeTrash(6);
    readAgain();

    expect(await screen.findByText("The trash holds 6 messages")).toBeTruthy();
  });

  it("goes once the trash it counted has been emptied, with nothing unread in it before or after", async () => {
    wholeTrash(5);
    const { readAgain } = show(0, vi.fn(), true);
    fireEvent.click(await screen.findByRole("button", { name: "Empty the trash" }));
    fireEvent.click(screen.getByRole("button", { name: "Delete them for good" }));
    await waitFor(() => expect(emptying).toHaveBeenCalledOnce());

    wholeTrash(0);
    readAgain();

    await waitFor(() =>
      expect(screen.queryByText(/^The trash holds|^Delete 5/)).toBeNull(),
    );
  });

  it("makes no offer it cannot count", async () => {
    counting.mockRejectedValue(new Error("refused"));
    show(3, vi.fn(), true);
    await waitFor(() => expect(counting).toHaveBeenCalled());
    await act(async () => {});

    expect(screen.queryByRole("button", { name: /empty/i })).toBeNull();
  });

  it("asks nothing of the core while the list shows the whole trash", async () => {
    show(3);
    await act(async () => {});

    expect(screen.getByText("The trash holds 3 messages")).toBeTruthy();
    expect(counting).not.toHaveBeenCalled();
  });
});
