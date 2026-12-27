import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { I18nProvider } from "@/shared/i18n";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import type { FolderDto } from "@/shared/ipc/generated/FolderDto";
import type { Asked } from "@/shared/ui/keys";

import type { Choice, ChosenAction } from "./chosen";
import { ChosenMessages } from "./ChosenMessages";

function folder(
  folderId: string,
  name: string,
  role: FolderDto["role"],
): FolderDto {
  return {
    folderId,
    name,
    role,
    total: 0,
    unread: 0,
    draftsHere: 0,
    canReceive: true,
    canBeChanged: false,
  };
}

/** Where three messages of the inbox could go: the account's archive and one folder of its own. */
const PLACES = [
  folder("3", "Archive", "archive"),
  folder("5", "Projects", "custom"),
];

const THREE = [
  { messageId: "11", folderId: "1" },
  { messageId: "12", folderId: "1" },
  { messageId: "13", folderId: "1" },
];

function choosing(over: Partial<Choice> = {}): Choice {
  return {
    chosen: THREE,
    unread: true,
    read: false,
    flagged: false,
    unflagged: true,
    refused: null,
    inTrash: false,
    archive: true,
    inJunk: false,
    junk: true,
    places: PLACES,
    act: vi.fn((_: ChosenAction) => Promise.resolve()),
    ...over,
  };
}

function show(choice: Choice, asked: Asked | null = null) {
  const view = render(
    <I18nProvider initial="en">
      <ChosenMessages choice={choice} asked={asked} />
    </I18nProvider>,
  );
  const again = (next: Choice, pressed = asked) =>
    view.rerender(
      <I18nProvider initial="en">
        <ChosenMessages choice={next} asked={pressed} />
      </I18nProvider>,
    );
  return { again };
}

function button(name: string) {
  return screen.getByRole("button", { name }) as HTMLButtonElement;
}

function openMoveTo() {
  fireEvent.pointerDown(button("Move to…"), { button: 0, ctrlKey: false });
}

const NO_ARCHIVE: CommandError = { code: "noArchive", message: "", path: null };

describe("ChosenMessages", () => {
  it("says how many messages are selected", () => {
    show(choosing());

    expect(
      screen.getByRole("heading", { name: "3 messages selected" }),
    ).toBeTruthy();
  });

  it.each([
    ["Archive", { what: "archive" }],
    ["Move to trash", { what: "throwAway" }],
    ["Mark as read", { what: "markRead", read: true }],
  ] as const)(
    "asks the list to do what %s says to all of them",
    (name, asked) => {
      const choice = choosing();
      show(choice);

      fireEvent.click(button(name));

      expect(choice.act).toHaveBeenCalledWith(asked);
    },
  );

  it("offers to mark them unread once none of them is unread", () => {
    const choice = choosing({ unread: false, read: true });
    show(choice);

    expect(screen.queryByRole("button", { name: "Mark as read" })).toBeNull();
    fireEvent.click(button("Mark as unread"));
    expect(choice.act).toHaveBeenCalledWith({ what: "markRead", read: false });
  });

  it("offers the folders the folders say they could go to, each by the name the sidebar gives it", async () => {
    const choice = choosing();
    show(choice);

    openMoveTo();
    // A folder with a role goes by the role's word, one of somebody's own by its name.
    expect(
      await screen.findByRole("menuitem", { name: "Archive" }),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("menuitem", { name: "Projects" }));

    expect(choice.act).toHaveBeenCalledWith({ what: "moveTo", folderId: "5" });
  });

  it("says so when no other folder takes them", async () => {
    show(choosing({ places: [] }));

    openMoveTo();

    expect(
      await screen.findByRole("menuitem", {
        name: "No other folder takes messages",
      }),
    ).toBeTruthy();
  });

  it("offers no move for messages selected from more than one folder", () => {
    // In a list that spans folders, or accounts, no one move takes all of them anywhere.
    show(choosing({ places: null }));

    expect(screen.queryByRole("button", { name: "Move to…" })).toBeNull();
    expect(button("Archive")).toBeTruthy();
  });

  it("greys archiving out where it would file none of them", () => {
    show(choosing({ archive: false }));

    expect(button("Archive").disabled).toBe(true);
    expect(button("Move to trash").disabled).toBe(false);
  });

  it("offers to delete them for good in the trash, which the list asks about first", () => {
    const choice = choosing({ inTrash: true });
    show(choice);

    expect(screen.queryByRole("button", { name: "Move to trash" })).toBeNull();
    fireEvent.click(button("Delete for good…"));

    expect(choice.act).toHaveBeenCalledWith({ what: "throwAway" });
  });

  it("asks nothing more while a press is on its way, and opens again once it is answered", async () => {
    let refuse: (reason: unknown) => void = () => {};
    const choice = choosing({
      act: vi.fn(() => new Promise<void>((_, rejected) => (refuse = rejected))),
    });
    show(choice);

    fireEvent.click(button("Archive"));
    expect(button("Move to trash").disabled).toBe(true);
    expect(button("Move to junk").disabled).toBe(true);
    fireEvent.click(button("Mark as read"));
    expect(choice.act).toHaveBeenCalledTimes(1);

    await act(async () => refuse(NO_ARCHIVE));

    expect(button("Archive").disabled).toBe(false);
  });

  it("says what the core refused, in its own sentence, under the selection it was about", () => {
    const { again } = show(choosing({ refused: NO_ARCHIVE }));

    expect(screen.getByRole("alert")).toBe(
      screen.getByText(
        "Lyonoyl Mail cannot tell which folder is the archive, so it archived nothing",
      ),
    );

    // A selection changed is a selection that was not refused.
    again(choosing({ refused: null }));
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("offers to flag them while any is not flagged, and to take the flags off once all are", () => {
    // Each press says which it is, as its button does, whatever has changed under the pointer.
    const some = choosing({ flagged: true, unflagged: true });
    show(some);
    expect(screen.queryByRole("button", { name: "Unflag" })).toBeNull();
    // Red says that a flag is there: not on the button that puts one on.
    expect(button("Flag").querySelector(".text-flag")).toBeNull();
    fireEvent.click(button("Flag"));
    expect(some.act).toHaveBeenCalledWith({ what: "flag", flagged: true });
    cleanup();

    const all = choosing({ flagged: true, unflagged: false });
    show(all);
    expect(screen.queryByRole("button", { name: "Flag" })).toBeNull();
    expect(button("Unflag").querySelector(".text-flag")).not.toBeNull();
    fireEvent.click(button("Unflag"));
    expect(all.act).toHaveBeenCalledWith({ what: "flag", flagged: false });
  });

  it("offers to move them to junk, and out of it once every one of them is there", () => {
    // Each press says which it is, as its button does, whatever has changed under the pointer.
    const outside = choosing();
    show(outside);
    expect(screen.queryByRole("button", { name: "Not junk" })).toBeNull();
    fireEvent.click(button("Move to junk"));
    expect(outside.act).toHaveBeenCalledWith({ what: "junk", junk: true });
    cleanup();

    const inside = choosing({ inJunk: true });
    show(inside);
    expect(screen.queryByRole("button", { name: "Move to junk" })).toBeNull();
    fireEvent.click(button("Not junk"));
    expect(inside.act).toHaveBeenCalledWith({ what: "junk", junk: false });
  });

  it("greys junk out where one of the accounts keeps none, and its key does nothing there", () => {
    const choice = choosing({ junk: false });
    const { again } = show(choice);
    expect(button("Move to junk").disabled).toBe(true);

    again(choice, { what: "junk" });

    expect(choice.act).not.toHaveBeenCalled();
  });

  it.each(["throwAway", "archive", "flag", "junk"] as const)(
    "does what the key for %s asks to all of them, once a press",
    (what) => {
      const choice = choosing();
      // The press before was about whatever stood here before they were selected.
      const { again } = show(choice, { what });
      expect(choice.act).not.toHaveBeenCalled();

      const press: Asked = { what };
      again(choice, press);
      again(choice, press);

      expect(choice.act).toHaveBeenCalledTimes(1);
      expect(choice.act).toHaveBeenCalledWith({ what });
    },
  );

  it("archives none of them on its key where the button is greyed", () => {
    const choice = choosing({ archive: false });
    const { again } = show(choice);

    again(choice, { what: "archive" });

    expect(choice.act).not.toHaveBeenCalled();
  });

  it("opens the menu of folders on its key, where a name's first letter finds it and Enter moves them", async () => {
    const choice = choosing();
    const { again } = show(choice);

    again(choice, { what: "moveTo" });
    const projects = await screen.findByRole("menuitem", { name: "Projects" });
    const menu = screen.getByRole("menu");
    await waitFor(() => expect(menu.contains(document.activeElement)).toBe(true));
    fireEvent.keyDown(document.activeElement ?? menu, { key: "p" });
    await waitFor(() => expect(document.activeElement).toBe(projects));
    fireEvent.keyDown(projects, { key: "Enter" });

    expect(choice.act).toHaveBeenCalledTimes(1);
    expect(choice.act).toHaveBeenCalledWith({ what: "moveTo", folderId: "5" });
  });

  it("gives the focus back to where it was once the menu its key opened is closed", async () => {
    const list = document.createElement("button");
    document.body.append(list);
    const choice = choosing();
    const { again } = show(choice);
    list.focus();

    again(choice, { what: "moveTo" });
    const projects = await screen.findByRole("menuitem", { name: "Projects" });
    await waitFor(() => expect(document.activeElement).not.toBe(list));
    fireEvent.keyDown(projects, { key: "Escape" });

    await waitFor(() => expect(document.activeElement).toBe(list));
    expect(screen.queryByRole("menu")).toBeNull();
    list.remove();
  });

  it("opens no menu on its key while a press is on its way", async () => {
    const choice = choosing({ act: vi.fn(() => new Promise<void>(() => {})) });
    const { again } = show(choice);

    again(choice, { what: "archive" });
    again(choice, { what: "moveTo" });
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(choice.act).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("opens no menu on its key where they are in several folders, nor later for ones of a single one", async () => {
    const apart = choosing({ places: null });
    const { again } = show(apart);
    const press: Asked = { what: "moveTo" };

    again(apart, press);
    again(choosing(), press);
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("closes the menu once they are in several folders, and does not open it by itself again", async () => {
    const choice = choosing();
    const { again } = show(choice);
    const press: Asked = { what: "moveTo" };
    again(choice, press);
    await screen.findByRole("menuitem", { name: "Projects" });

    again(choosing({ places: null }), press);
    await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
    again(choosing(), press);
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(screen.queryByRole("menu")).toBeNull();
  });

  it.each(["answer", "answerAll", "forward", "nextUnread", "previousUnread"] as const)(
    "does nothing on the key for %s, which is asked of one message or of the list",
    (what) => {
      const choice = choosing();
      const { again } = show(choice);

      again(choice, { what });

      expect(choice.act).not.toHaveBeenCalled();
    },
  );
});
