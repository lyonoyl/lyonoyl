import { readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import {
  LONGEST_FOLDER_NAME,
  archiveFor,
  folderBadge,
  keepsJunk,
  unreadBadge,
  whereItCanGo,
  withReadChanges,
  type ReadChange,
} from "./folder";
import type { AccountNodeDto } from "@/shared/ipc/generated/AccountNodeDto";
import type { FolderRoleDto } from "@/shared/ipc/generated/FolderRoleDto";

function folder(
  role: FolderRoleDto,
  unread: number,
  total = 10,
  draftsHere = 0,
) {
  return { role, unread, total, draftsHere };
}

describe("what a folder shows beside its name", () => {
  it.each<FolderRoleDto>(["inbox", "custom", "junk", "flagged"])(
    "counts unread mail in %s, where mail arrives and waits",
    (role) => {
      expect(folderBadge(folder(role, 3))).toEqual({
        count: 3,
        label: "folder.unread",
      });
    },
  );

  it("counts unread mail in the Trash, so a message thrown away unread is not lost from every count", () => {
    expect(folderBadge(folder("trash", 3))).toEqual({
      count: 3,
      label: "folder.unread",
    });
  });

  it("says nothing beside the Trash once everything in it has been read", () => {
    expect(folderBadge(folder("trash", 0))).toBeNull();
  });

  it.each<FolderRoleDto>(["sent", "archive", "allMail"])(
    "shows nothing beside %s, however the server flagged what is in it",
    (role) => {
      expect(folderBadge(folder(role, 7))).toBeNull();
    },
  );

  it("counts drafts rather than unread ones, because a draft was written here", () => {
    expect(folderBadge(folder("drafts", 0, 4))).toEqual({
      count: 4,
      label: "folder.draftCount",
    });
  });

  it("counts the drafts on the server and the ones written here together, as the folder shows them", () => {
    expect(folderBadge(folder("drafts", 0, 1, 2))).toEqual({
      count: 3,
      label: "folder.draftCount",
    });
  });

  it("counts a draft written here when the server's folder is empty", () => {
    // The folder shows it, so a count of nought beside it would be a number about a different list.
    expect(folderBadge(folder("drafts", 0, 0, 1))).toEqual({
      count: 1,
      label: "folder.draftCount",
    });
  });

  it("says nothing about an empty draft folder", () => {
    expect(folderBadge(folder("drafts", 0, 0, 0))).toBeNull();
  });

  it("says nothing where everything has been read", () => {
    expect(folderBadge(folder("inbox", 0))).toBeNull();
  });

  it("gives an account its own row the same unread badge", () => {
    expect(unreadBadge(5)).toEqual({ count: 5, label: "folder.unread" });
    expect(unreadBadge(0)).toBeNull();
  });
});

describe("counts with what a person marked laid over them", () => {
  const counted = (): AccountNodeDto[] => [
    {
      archive: null,
      place: 0,
      accountId: "acc-1",
      email: "zeta@example.com",
      displayName: "",
      collapsed: false,
      signsIn: "password" as const,
      answered: true,
      unread: 3,
      folders: [
        {
          folderId: "1",
          name: "INBOX",
          role: "inbox",
          total: 9,
          unread: 3,
          draftsHere: 0,
          canReceive: true,
          canBeChanged: false,
        },
        {
          folderId: "2",
          name: "Lists",
          role: "custom",
          total: 4,
          unread: 1,
          draftsHere: 0,
          canReceive: true,
          canBeChanged: true,
        },
      ],
    },
  ];
  const change = (
    folderId: string,
    unread: -1 | 1,
    asked: number | null = 150,
  ): ReadChange => ({ folderId, unread, asked, askedAt: 0 });

  it("moves an inbox and the account it belongs to, in one go", () => {
    const [account] = withReadChanges(counted(), [change("1", -1)], 100);

    expect(account.folders[0].unread).toBe(2);
    expect(account.unread).toBe(2);
  });

  it("moves a folder that is not an inbox and leaves the account's inbox count alone", () => {
    const [account] = withReadChanges(counted(), [change("2", -1)], 100);

    expect(account.folders[1].unread).toBe(0);
    expect(account.unread).toBe(3);
  });

  it("is not laid over counts that already hold it", () => {
    // Counts read once the queue had got as far as the write hold it, whenever the read began: a
    // read already on its way when the change was written can come back with it. Laid over it
    // again, the number drops twice for one message.
    const [before] = withReadChanges(counted(), [change("1", -1, 150)], 149);
    const [holding] = withReadChanges(counted(), [change("1", -1, 150)], 150);
    const [after] = withReadChanges(counted(), [change("1", -1, 150)], 200);

    expect(before.folders[0].unread).toBe(2);
    expect(holding.folders[0].unread).toBe(3);
    expect(after.folders[0].unread).toBe(3);
  });

  it("is laid over whatever was read until the write answers", () => {
    // A read can hold it only once it is written, and the answer follows the writing by the
    // moment it takes to say so; dropped until then, the number would go back up under the dot.
    const [account] = withReadChanges(counted(), [change("1", -1, null)], 999);

    expect(account.folders[0].unread).toBe(2);
  });

  it("never counts below nothing", () => {
    const [account] = withReadChanges(
      counted(),
      [change("2", -1), change("2", -1)],
      100,
    );

    expect(account.folders[1].unread).toBe(0);
  });

  it("marks up as well as down", () => {
    const [account] = withReadChanges(counted(), [change("1", 1)], 100);

    expect(account.folders[0].unread).toBe(4);
    expect(account.unread).toBe(4);
  });

  it("hands back what it was given when nothing is laid over it", () => {
    const accounts = counted();

    expect(withReadChanges(accounts, [], 100)).toBe(accounts);
    expect(withReadChanges(accounts, [change("1", -1, 50)], 100)).toBe(
      accounts,
    );
  });
});

describe("where archiving files a message", () => {
  // As the core tells it for each account: here the first archives into its folder 2, as Gmail's
  // All Mail is, and the second marks nowhere.
  const tree = {
    accounts: [
      { folders: [{ folderId: "1" }, { folderId: "2" }], archive: "2" },
      { folders: [{ folderId: "11" }], archive: null },
    ],
  } as unknown as Parameters<typeof archiveFor>[0];

  it("answers with what the core told of the account the folder is in", () => {
    expect(archiveFor(tree, "1")).toBe("2");
    expect(archiveFor(tree, "2")).toBe("2");
    expect(archiveFor(tree, "11")).toBeNull();
  });

  it("answers nothing for a folder no account here holds", () => {
    expect(archiveFor(tree, "99")).toBeNull();
  });
});

describe("whether an account keeps junk", () => {
  // The second has a folder named Junk that its server marks for nothing.
  const folder = (folderId: string, name: string, role: FolderRoleDto) => ({
    folderId,
    name,
    role,
  });
  const tree = {
    accounts: [
      {
        folders: [
          folder("1", "INBOX", "inbox"),
          folder("2", "Spam", "junk"),
        ],
      },
      {
        folders: [
          folder("11", "INBOX", "inbox"),
          folder("12", "Junk", "custom"),
        ],
      },
    ],
  } as unknown as Parameters<typeof keepsJunk>[0];

  it("goes by what the server marks a folder for in the account the message is in, never by a name", () => {
    expect(keepsJunk(tree, "1")).toBe(true);
    expect(keepsJunk(tree, "2")).toBe(true);
    expect(keepsJunk(tree, "11")).toBe(false);
    expect(keepsJunk(tree, "12")).toBe(false);
  });

  it("is not so for a folder no account here holds", () => {
    expect(keepsJunk(tree, "99")).toBe(false);
  });
});

describe("where a message can be moved", () => {
  const folder = (folderId: string, canReceive = true) => ({
    folderId,
    name: `Folder ${folderId}`,
    role: "custom" as const,
    total: 0,
    unread: 0,
    draftsHere: 0,
    canReceive,
    canBeChanged: true,
  });
  const TREE = {
    accounts: [
      { folders: [folder("1"), folder("2", false), folder("3")] },
      { folders: [folder("7"), folder("8")] },
    ],
  };

  it("offers the other folders of its account that take messages", () => {
    expect(whereItCanGo(TREE, "1").map((one) => one.folderId)).toEqual(["3"]);
    expect(whereItCanGo(TREE, "8").map((one) => one.folderId)).toEqual(["7"]);
  });

  it("offers nothing for a folder no account holds", () => {
    expect(whereItCanGo(TREE, "99")).toEqual([]);
  });
});

describe("LONGEST_FOLDER_NAME", () => {
  it("is the core's own bound on a folder's name", () => {
    // One rule written twice, in two languages: read from the core's source so the field never
    // lets through a name the core refuses for its length.
    const domain = readFileSync(
      join(__dirname, "..", "..", "crates/lyonoyl-domain/src/folder.rs"),
      "utf8",
    );
    const core = /pub const LONGEST_FOLDER_NAME: usize = ([\d_]+);/.exec(domain);

    expect(Number(core?.[1].replace(/_/g, ""))).toBe(LONGEST_FOLDER_NAME);
  });
});
