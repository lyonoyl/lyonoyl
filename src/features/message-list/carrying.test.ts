import { describe, expect, it, vi } from "vitest";

import type { FolderDto } from "@/shared/ipc/generated/FolderDto";
import type { MailboxTreeDto } from "@/shared/ipc/generated/MailboxTreeDto";
import { carriedBy } from "./carrying";
import type { Choice, ChosenAction } from "./chosen";

function folder(
  folderId: string,
  role: FolderDto["role"],
  canReceive = true,
): FolderDto {
  return {
    folderId,
    name: folderId,
    role,
    total: 0,
    unread: 0,
    draftsHere: 0,
    canReceive,
    canBeChanged: role === "custom",
  };
}

function account(accountId: string, folders: FolderDto[]) {
  return {
    accountId,
    email: `${accountId}@example.com`,
    displayName: "",
    collapsed: false,
    place: 0,
    signsIn: "password" as const,
    answered: true,
    unread: 0,
    folders,
    archive: null,
  };
}

const TREE: MailboxTreeDto = {
  askedThrough: 0,
  accounts: [
    account("acc-1", [
      folder("1", "inbox"),
      folder("2", "sent", false),
      folder("4", "custom"),
    ]),
    account("acc-2", [folder("9", "inbox")]),
  ],
};

/** Several messages selected together, as the list hands them to a row among them. */
function together(places: FolderDto[] | null): Choice {
  return {
    chosen: [
      { messageId: "m-1", folderId: "1" },
      { messageId: "m-2", folderId: "1" },
    ],
    unread: false,
    read: true,
    flagged: false,
    unflagged: true,
    refused: null,
    inTrash: false,
    archive: true,
    inJunk: false,
    junk: true,
    places,
    act: vi.fn().mockResolvedValue(undefined),
  };
}

describe("what dragging a row carries", () => {
  it("carries one message to the folders its Move To offers, and files it the way that does", () => {
    const onMove = vi.fn();

    const mail = carriedBy({
      messageId: "m-1",
      folderId: "1",
      together: null,
      tree: TREE,
      onMove,
    });
    mail?.fileInto("4");

    // Not the folder it is in, not one that takes no messages, not another account's.
    expect(mail?.into).toEqual(["4"]);
    expect(onMove).toHaveBeenCalledWith("m-1", "1", "4");
  });

  it("carries the messages selected together to where they could all go, and files them as one press", () => {
    const onMove = vi.fn();
    const several = together([folder("4", "custom"), folder("5", "custom")]);

    const mail = carriedBy({
      messageId: "m-1",
      folderId: "1",
      together: several,
      tree: TREE,
      onMove,
    });
    mail?.fileInto("5");

    expect(mail?.into).toEqual(["4", "5"]);
    expect(several.act).toHaveBeenCalledWith({ what: "moveTo", folderId: "5" });
    expect(onMove).not.toHaveBeenCalled();
  });

  it("leaves what the core refused to the reading pane, and lets nothing escape", async () => {
    const asked: ChosenAction[] = [];
    const several = together([folder("4", "custom")]);
    // A plain function rather than a mock: a mock watches every promise it hands back, and a
    // refusal it watches is never one that nobody caught.
    several.act = (action) => {
      asked.push(action);
      return Promise.reject({ code: "offline", message: "", path: null });
    };

    carriedBy({
      messageId: "m-1",
      folderId: "1",
      together: several,
      tree: TREE,
      onMove: vi.fn(),
    })?.fileInto("4");
    // A refusal nobody caught fails the run once the queue has been through it.
    await new Promise((resolve) => setTimeout(resolve, 0));

    expect(asked).toEqual([{ what: "moveTo", folderId: "4" }]);
  });

  it("carries nothing where Move To offers nowhere", () => {
    const onMove = vi.fn();
    const from = { messageId: "m-1", folderId: "1", onMove };

    // Several from more than one folder, which no one move takes.
    expect(carriedBy({ ...from, together: together(null), tree: TREE })).toBeNull();
    // A folder with nowhere else in its account to file to.
    expect(carriedBy({ ...from, together: together([]), tree: TREE })).toBeNull();
    // The folders not read yet.
    expect(carriedBy({ ...from, together: null, tree: null })).toBeNull();
  });
});
