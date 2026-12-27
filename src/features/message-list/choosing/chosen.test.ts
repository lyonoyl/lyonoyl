import { describe, expect, it } from "vitest";

import type { FolderDto } from "@/shared/ipc/generated/FolderDto";
import type { ListRowDto } from "@/shared/ipc/generated/ListRowDto";
import type { MailboxTreeDto } from "@/shared/ipc/generated/MailboxTreeDto";

import {
  asChosen,
  between,
  factsOf,
  lastOf,
  named,
  NONE,
  stretch,
  toggled,
  type One,
} from "./chosen";

function row(
  messageId: string,
  folderId: string | null = "1",
  unread = false,
): ListRowDto {
  return {
    inConversation: 1,
    conversationId: null,
    messageId,
    stopped: null,
    folderId,
    subject: null,
    sender: null,
    preview: null,
    receivedAt: 0,
    unread,
    flagged: false,
    othersFlagged: false,
    leaving: false,
    arriving: false,
  };
}

function one(messageId: string, folderId = "1", unread = false): One {
  return { messageId, folderId, unread, flagged: false };
}

/** Six rows, the fourth still loading and the fifth in no folder this device knows. */
const ROWS: (ListRowDto | undefined)[] = [
  row("a"),
  row("b", "1", true),
  row("c"),
  undefined,
  row("e", null),
  row("f", "2"),
];
const rowAt = (index: number) => ROWS[index];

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

function account(
  accountId: string,
  folders: FolderDto[],
  archive: string | null = null,
) {
  return {
    archive,
    accountId,
    email: `${accountId}@example.com`,
    displayName: accountId,
    collapsed: false,
    place: 0,
    signsIn: "password" as const,
    answered: true,
    unread: 0,
    folders,
  };
}

/**
 * One account that keeps an archive, a trash and junk, one that marks no folder to archive into and
 * none for junk, and one that keeps junk, marks no archive and has all its mail in one folder,
 * which the core says it archives in, as Gmail does.
 */
const TREE = {
  askedThrough: 0,
  accounts: [
    account(
      "a",
      [
        folder("1", "inbox"),
        folder("2", "drafts", false),
        folder("3", "archive"),
        folder("4", "trash"),
        folder("5", "custom"),
        folder("6", "junk"),
      ],
      "3",
    ),
    account("b", [folder("11", "inbox"), folder("14", "trash")]),
    account(
      "c",
      [folder("21", "inbox"), folder("22", "allMail"), folder("23", "junk")],
      "22",
    ),
  ],
} as unknown as MailboxTreeDto;

describe("several messages selected together", () => {
  it("takes every row from one place to the other, either way round", () => {
    expect([...stretch(0, 2, rowAt).keys()]).toEqual(["a", "b", "c"]);
    expect([...stretch(2, 0, rowAt).keys()]).toEqual(["a", "b", "c"]);
  });

  it("leaves out a row still loading and a row nothing can be done to, and keeps whether each is unread", () => {
    expect([...stretch(1, 5, rowAt).values()]).toEqual([
      one("b", "1", true),
      one("c"),
      one("f", "2"),
    ]);
    expect(asChosen(undefined)).toBeNull();
    expect(asChosen(row("e", null))).toBeNull();
  });

  it("adds a message once, and takes it out on the second time", () => {
    const added = toggled(NONE, one("a"));

    expect([...added.keys()]).toEqual(["a"]);
    expect(toggled(added, one("a")).size).toBe(0);
    // Nothing selected is never changed in place: it is what every list starts from.
    expect(NONE.size).toBe(0);
  });

  it("knows the one selected last", () => {
    const picked = toggled(toggled(NONE, one("c")), one("a"));

    expect(lastOf(picked)?.messageId).toBe("a");
    expect(lastOf(NONE)).toBeUndefined();
  });

  it("names them to the core as the message and its folder alone, in the order they came", () => {
    expect(named([one("b", "1", true), one("a", "2")])).toEqual([
      { messageId: "b", folderId: "1" },
      { messageId: "a", folderId: "2" },
    ]);
    expect(named([])).toEqual([]);
  });
});

describe("every member between two", () => {
  const MEMBERS = ["m", "n", "o", "p"].map((id) => one(id));

  it("takes both ends and everything between, either way round", () => {
    expect([...(between(MEMBERS, "n", "p")?.keys() ?? [])]).toEqual([
      "n",
      "o",
      "p",
    ]);
    expect([...(between(MEMBERS, "p", "n")?.keys() ?? [])]).toEqual([
      "n",
      "o",
      "p",
    ]);
    expect([...(between(MEMBERS, "o", "o")?.keys() ?? [])]).toEqual(["o"]);
  });

  it("takes nothing when either end is no longer a member", () => {
    expect(between(MEMBERS, "n", "gone")).toBeNull();
    expect(between(MEMBERS, "gone", "n")).toBeNull();
    expect(between([], "n", "p")).toBeNull();
  });
});

describe("what the folders say about the messages selected", () => {
  it("offers what would be offered anywhere, and nothing for good, while the folders are not read", () => {
    expect(factsOf(null, [one("a", "4")])).toEqual({
      inTrash: false,
      archive: true,
      inJunk: false,
      junk: true,
      places: null,
    });
    expect(factsOf(TREE, [])).toEqual({
      inTrash: false,
      archive: true,
      inJunk: false,
      junk: true,
      places: null,
    });
  });

  it("is in the trash only when every one of them is in its account's trash", () => {
    expect(factsOf(TREE, [one("a", "4"), one("b", "14")]).inTrash).toBe(true);
    expect(factsOf(TREE, [one("a", "4"), one("b", "1")]).inTrash).toBe(false);
  });

  it("archives only where every account keeps an archive and not every one of them is in it", () => {
    expect(factsOf(TREE, [one("a", "1"), one("b", "3")]).archive).toBe(true);
    expect(factsOf(TREE, [one("a", "3"), one("b", "3")]).archive).toBe(false);
    // An account that marks neither an archive nor all its mail has nowhere to archive to,
    // whatever the other one has.
    expect(factsOf(TREE, [one("a", "1"), one("b", "11")]).archive).toBe(false);
    // Nor has a folder no account here holds.
    expect(factsOf(TREE, [one("a", "99")]).archive).toBe(false);
    // Where the core says an account archives in all its mail, a message there is archived
    // already, and one in its inbox is not.
    expect(factsOf(TREE, [one("a", "21")]).archive).toBe(true);
    expect(factsOf(TREE, [one("a", "22")]).archive).toBe(false);
    expect(factsOf(TREE, [one("a", "22"), one("b", "1")]).archive).toBe(true);
  });

  it("is junk only when every one of them is in its account's junk", () => {
    expect(factsOf(TREE, [one("a", "6"), one("b", "23")]).inJunk).toBe(true);
    expect(factsOf(TREE, [one("a", "6"), one("b", "1")]).inJunk).toBe(false);
    expect(factsOf(TREE, [one("a", "4")]).inJunk).toBe(false);
  });

  it("moves to junk only where every account they are in keeps any", () => {
    expect(factsOf(TREE, [one("a", "1"), one("b", "21")]).junk).toBe(true);
    // Out of it as well: what is in junk is in an account that keeps it.
    expect(factsOf(TREE, [one("a", "6")]).junk).toBe(true);
    expect(factsOf(TREE, [one("a", "1"), one("b", "11")]).junk).toBe(false);
    expect(factsOf(TREE, [one("a", "99")]).junk).toBe(false);
  });

  it("moves from one folder only, into the others of its account that take messages", () => {
    expect(
      factsOf(TREE, [one("a", "1"), one("b", "1")]).places?.map(
        (place) => place.folderId,
      ),
    ).toEqual(["3", "4", "5", "6"]);
    expect(factsOf(TREE, [one("a", "1"), one("b", "5")]).places).toBeNull();
    expect(factsOf(TREE, [one("a", "1"), one("b", "11")]).places).toBeNull();
  });
});
