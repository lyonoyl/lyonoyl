import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import type { ComponentProps } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { I18nProvider } from "@/shared/i18n";
import type { AccountNodeDto } from "@/shared/ipc/generated/AccountNodeDto";
import type { ForwardDto } from "@/shared/ipc/generated/ForwardDto";
import type { MailboxTreeDto } from "@/shared/ipc/generated/MailboxTreeDto";
import type { LinkAsked } from "@/shared/ipc/generated/LinkAsked";
import type { MessageDetailsDto } from "@/shared/ipc/generated/MessageDetailsDto";
import type { Asked } from "@/shared/ui/keys";
import { MessageReader } from "./MessageReader";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return {
    ...actual,
    getMessage: vi.fn(),
    openMessageBody: vi.fn(),
    closeMessageBody: vi.fn(),
    saveMessage: vi.fn(),
    answerAudience: vi.fn(),
    forwardMessage: vi.fn(),
    forgetAttachment: vi.fn(),
    archiveMessage: vi.fn(),
    deleteMessage: vi.fn(),
    moveMessage: vi.fn(),
    junkMessages: vi.fn(),
    getMailboxTree: vi.fn(),
    undoAction: vi.fn(),
    onMessageLink: vi.fn(),
    writeFromLink: vi.fn(),
    printMessage: vi.fn(),
  };
});

const {
  getMessage,
  openMessageBody,
  closeMessageBody,
  saveMessage,
  answerAudience,
  forwardMessage,
  forgetAttachment,
  archiveMessage,
  deleteMessage,
  moveMessage,
  junkMessages,
  getMailboxTree,
  undoAction,
  onMessageLink,
  writeFromLink,
  printMessage,
} = await import("@/shared/ipc/client");
const printing = vi.mocked(printMessage);
const onLink = vi.mocked(onMessageLink);
const writingFrom = vi.mocked(writeFromLink);
const message = vi.mocked(getMessage);
const bodyOf = vi.mocked(openMessageBody);
const forget = vi.mocked(closeMessageBody);
const save = vi.mocked(saveMessage);
const asking = vi.mocked(answerAudience);
const forwarding = vi.mocked(forwardMessage);
const lettingGo = vi.mocked(forgetAttachment);
const archiving = vi.mocked(archiveMessage);
const moving = vi.mocked(moveMessage);
const junking = vi.mocked(junkMessages);
const tree = vi.mocked(getMailboxTree);

/** The sidebar as the core answers it, read before anything was asked for. */
function sidebar(accounts: Omit<AccountNodeDto, "archive">[]): MailboxTreeDto {
  return {
    accounts: accounts.map((account) => ({ ...account, archive: null })),
    askedThrough: 0,
  };
}
const deleting = vi.mocked(deleteMessage);
const undoing = vi.mocked(undoAction);

const DETAILS: MessageDetailsDto = {
  messageId: "42",
  subject: "Quarterly report",
  sender: "Zeta Quorin",
  senderAddress: "zeta@example.com",
  to: { shown: ["someone@example.com", "kappa@example.net"], all: 2 },
  cc: { shown: ["sigma@example.org"], all: 1 },
  receivedAt: 1_700_000_000,
  unread: true,
  bodyState: "headersOnly",
  accountId: "acc-1",
  addressedToMore: true,
  named: "quarterly@example.com",
  chain: ["kickoff@example.com", "agenda@example.com"],
  placements: [
    { folderId: "1", folderName: "INBOX", folderRole: "inbox" },
    { folderId: "7", folderName: "Projects 2026", folderRole: "custom" },
  ],
  flaggedIn: [],
  archive: "9",
  junk: ["6"],
};

/** The value beside the term the header names it by. */
function row(term: string): HTMLElement {
  const named = Array.from(document.querySelectorAll("dt")).find(
    (each) => each.textContent === term,
  );
  const value = named?.nextElementSibling;
  if (!(value instanceof HTMLElement) || value.tagName !== "DD") {
    throw new Error(`no line named ${term}`);
  }
  return value;
}

/** The reader, and a way to open another message in the same one. */
function renderReaderAgain(messageId: string) {
  const onReply = vi.fn();
  const { rerender } = render(
    <I18nProvider initial="en">
      <MessageReader messageId={messageId} folderId="1" onReply={onReply} />
    </I18nProvider>,
  );
  return {
    rerenderWith: (next: string) =>
      rerender(
        <I18nProvider initial="en">
          <MessageReader messageId={next} folderId="1" onReply={onReply} />
        </I18nProvider>,
      ),
  };
}

function renderWriting(messageId: string, language = "en") {
  const onWrite = vi.fn();
  render(
    <I18nProvider initial={language}>
      <MessageReader
        messageId={messageId}
        folderId="1"
        onReply={vi.fn()}
        onWrite={onWrite}
      />
    </I18nProvider>,
  );
  return { onWrite };
}

function renderReader(messageId: string | null, language = "en") {
  const onReply = vi.fn();
  render(
    <I18nProvider initial={language}>
      <MessageReader messageId={messageId} folderId="1" onReply={onReply} />
    </I18nProvider>,
  );
  return { onReply };
}

beforeEach(() => {
  onLink.mockReset();
  onLink.mockResolvedValue(() => {});
  writingFrom.mockReset();
  bodyOf.mockResolvedValue({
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
  forget.mockResolvedValue(undefined);
  junking.mockReset();
  junking.mockImplementation(async (chosen) => chosen);
  message.mockReset();
  save.mockReset();
  save.mockResolvedValue({ name: "Quarterly report.eml" });
  asking.mockReset();
  asking.mockResolvedValue({ to: ["zeta@example.com"], cc: [], quoted: "" });
  forwarding.mockReset();
  forwarding.mockResolvedValue({
    to: ["kappa@example.net"],
    cc: [],
    text: "The figures for the quarter.",
    files: [{ token: "t1", name: "report.pdf", bytes: "2048" }],
    leftBehind: [],
    original: null,
  });
  lettingGo.mockReset();
  lettingGo.mockResolvedValue(undefined);
  // Reset rather than left standing: a call another test made is not one this test caused.
  archiving.mockReset();
  archiving.mockResolvedValue(true);
  deleting.mockReset();
  deleting.mockResolvedValue(true);
  moving.mockReset();
  moving.mockResolvedValue(true);
  tree.mockReset();
  tree.mockResolvedValue(
    sidebar([
      {
        place: 0,
        accountId: "acc-1",
        email: "someone@example.com",
        displayName: "Someone",
        collapsed: false,
        signsIn: "password" as const,
        answered: true,
        unread: 0,
        folders: [
          {
            folderId: "1",
            name: "INBOX",
            role: "inbox",
            total: 1,
            unread: 0,
            draftsHere: 0,
            canReceive: true,
            canBeChanged: false,
          },
          {
            folderId: "8",
            name: "Work",
            role: "custom",
            total: 0,
            unread: 0,
            draftsHere: 0,
            canReceive: true,
            canBeChanged: true,
          },
          {
            folderId: "9",
            name: "Sent",
            role: "sent",
            total: 0,
            unread: 0,
            draftsHere: 0,
            canReceive: false,
            canBeChanged: false,
          },
        ],
      },
    ]),
  );
  undoing.mockResolvedValue(true);
});

describe("MessageReader", () => {
  it("files in the folder it is being read in, not the first one the message sits in", async () => {
    // A message can be in an inbox and in a folder somebody made at the same time. Read off the
    // message, the answer was whichever placement the index listed first — and those are ordered by
    // role, which puts a folder somebody made before the inbox. Archiving from the reader then took
    // the message out of a folder nobody was looking at.
    message.mockResolvedValue({
      ...DETAILS,
      placements: [
        { folderId: "7", folderName: "Projects 2026", folderRole: "custom" },
        { folderId: "1", folderName: "INBOX", folderRole: "inbox" },
      ],
    });

    render(
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" />
      </I18nProvider>,
    );
    await screen.findByText("Quarterly report");

    fireEvent.click(screen.getByRole("button", { name: "Archive" }));

    await waitFor(() => expect(archiving).toHaveBeenCalledWith("42", "1"));
  });
  it("asks for nothing until a message is opened", () => {
    renderReader(null);

    expect(screen.getByText("Select a message to read it")).toBeTruthy();
    expect(message).not.toHaveBeenCalled();
  });

  it("shows what the index holds about the message", async () => {
    message.mockResolvedValue(DETAILS);
    renderReader("42");

    expect(await screen.findByText("Quarterly report")).toBeTruthy();
    // The name the message gave, then the address it came from, as mail writes them, so the line
    // copies as an address.
    expect(row("From").textContent).toBe("Zeta Quorin <zeta@example.com>");
  });

  it("shows a name written to look like an address beside the address the message came from", async () => {
    message.mockResolvedValue({ ...DETAILS, sender: "kappa@example.net" });
    renderReader("42");
    await screen.findByText("Quarterly report");

    expect(row("From").textContent).toBe(
      "kappa@example.net <zeta@example.com>",
    );
  });

  it.each([
    [
      "the address once where the message gave no name",
      { sender: "zeta@example.com" },
      "zeta@example.com",
    ],
    [
      "the name alone where the message gave no address",
      { senderAddress: null },
      "Zeta Quorin",
    ],
    [
      "that nobody is known where the message named nobody",
      { sender: null, senderAddress: null },
      "Unknown sender",
    ],
  ])("says %s", async (_, over, said) => {
    message.mockResolvedValue({ ...DETAILS, ...over });
    renderReader("42");
    await screen.findByText("Quarterly report");

    expect(row("From").textContent).toBe(said);
  });

  it("sets the name and the address apart in a window that runs right to left", async () => {
    // A name can carry a character that turns the text after it around: the address stands apart.
    message.mockResolvedValue({ ...DETAILS, sender: "Zeta\u202E Quorin" });
    renderReader("42", "ar");
    await screen.findByText("Quarterly report");

    const [name, address, ...more] = Array.from(
      row("من").querySelectorAll("bdi"),
    );
    expect(more).toEqual([]);
    expect(name.textContent).toBe("Zeta\u202E Quorin");
    expect(address.textContent).toBe("<zeta@example.com>");
    expect(name.contains(address)).toBe(false);
  });

  it("opens a new message to the address it came from, written from the account it came to", async () => {
    message.mockResolvedValue(DETAILS);
    const { onWrite } = renderWriting("42");
    await screen.findByText("Quarterly report");

    fireEvent.click(
      screen.getByRole("button", { name: "Write to zeta@example.com" }),
    );

    expect(onWrite).toHaveBeenCalledTimes(1);
    expect(onWrite).toHaveBeenCalledWith({
      to: "zeta@example.com",
      cc: "",
      bcc: "",
      subject: "",
      body: "",
      answering: null,
      chain: [],
      fromAccount: "acc-1",
    });
  });

  it("makes the address a link and leaves the name as it is", async () => {
    message.mockResolvedValue(DETAILS);
    renderWriting("42");
    await screen.findByText("Quarterly report");

    const pressed = Array.from(row("From").querySelectorAll("button"));
    // The brackets go with the address, so a line never breaks between them.
    expect(pressed.map((button) => button.textContent)).toEqual([
      "<zeta@example.com>",
    ]);
    expect(row("From").textContent).toBe("Zeta Quorin <zeta@example.com>");
  });

  it("makes the address a link where the message gave no name", async () => {
    message.mockResolvedValue({ ...DETAILS, sender: "zeta@example.com" });
    const { onWrite } = renderWriting("42");
    await screen.findByText("Quarterly report");

    fireEvent.click(
      screen.getByRole("button", { name: "Write to zeta@example.com" }),
    );

    expect(onWrite).toHaveBeenCalledWith(
      expect.objectContaining({ to: "zeta@example.com" }),
    );
  });

  it.each([
    ["To", "kappa@example.net"],
    ["Copy to", "sigma@example.org"],
  ])("opens a new message to an address in %s", async (line, address) => {
    message.mockResolvedValue(DETAILS);
    const { onWrite } = renderWriting("42");
    await screen.findByText("Quarterly report");

    const link = Array.from(row(line).querySelectorAll("button")).find(
      (button) => button.textContent === address,
    );
    fireEvent.click(link!);

    expect(link?.getAttribute("aria-label")).toBe(`Write to ${address}`);
    expect(onWrite).toHaveBeenCalledWith(
      expect.objectContaining({ to: address, fromAccount: "acc-1" }),
    );
  });

  it("makes every address of a long list a link once it is unfolded, and the count stays a count", async () => {
    const crowd = Array.from(
      { length: 6 },
      (_, at) => `person.${at + 1}@example.org`,
    );
    message.mockResolvedValue({ ...DETAILS, to: { shown: crowd, all: 6 } });
    renderWriting("42");
    await screen.findByText("Quarterly report");

    const named = () =>
      Array.from(row("To").querySelectorAll("button[aria-label]")).map(
        (button) => button.textContent,
      );
    expect(named()).toEqual(crowd.slice(0, 3));

    fireEvent.click(screen.getByRole("button", { name: "3 more" }));

    expect(named()).toEqual(crowd);
  });

  it("shows the addresses as text where the window cannot open a new message", async () => {
    message.mockResolvedValue(DETAILS);
    renderReader("42");
    await screen.findByText("Quarterly report");

    for (const line of ["From", "To", "Copy to"]) {
      expect(row(line).querySelector("button")).toBeNull();
    }
  });

  it("keeps each linked address set apart in a window that runs right to left", async () => {
    message.mockResolvedValue(DETAILS);
    renderWriting("42", "ar");
    await screen.findByText("Quarterly report");

    const links = Array.from(row("من").querySelectorAll("button"));
    expect(links.map((link) => link.querySelector("bdi")?.textContent)).toEqual(
      ["zeta@example.com"],
    );
  });

  it("names who the message is for under who it is from, then who is kept informed", async () => {
    message.mockResolvedValue(DETAILS);
    renderReader("42");
    await screen.findByText("Quarterly report");

    const terms = Array.from(document.querySelectorAll("dt")).map((term) => term.textContent);
    expect(terms).toEqual(["From", "To", "Copy to", "Received", "In folders"]);
    // Joined the way the language joins a list, as the folders below are.
    expect(row("To").textContent).toBe("someone@example.com and kappa@example.net");
    // The words the header of a message sent from here gives the same line.
    expect(row("Copy to").textContent).toBe("sigma@example.org");
  });

  it("leaves out a line naming nobody, and the size, which its files say for themselves", async () => {
    message.mockResolvedValue({ ...DETAILS, cc: { shown: [], all: 0 } });
    renderReader("42");
    await screen.findByText("Quarterly report");

    const terms = Array.from(document.querySelectorAll("dt")).map((term) => term.textContent);
    expect(terms).toEqual(["From", "To", "Received", "In folders"]);
  });

  it("shows three of a long list and how many more, and the rest when asked", async () => {
    // Forty people above the text would push the text off the screen.
    const crowd = Array.from({ length: 40 }, (_, at) => `sigma.${at}@example.org`);
    message.mockResolvedValue({ ...DETAILS, to: { shown: crowd, all: 40 } });
    renderReader("42");
    await screen.findByText("Quarterly report");

    // How many more is the last of the list, and the button that shows them.
    const more = within(row("To")).getByRole("button", { name: "37 more" });
    expect(row("To").textContent).toBe(
      "sigma.0@example.org, sigma.1@example.org, sigma.2@example.org, and 37 more",
    );
    expect(more.getAttribute("aria-expanded")).toBe("false");

    more.focus();
    fireEvent.click(more);
    // The keyboard that pressed it is on the button that folds them again.
    const fewer = within(row("To")).getByRole("button", { name: "Show fewer" });
    await waitFor(() => expect(document.activeElement).toBe(fewer));
    expect(fewer.getAttribute("aria-expanded")).toBe("true");
    expect(row("To").textContent).toBe(
      `${crowd.slice(0, -1).join(", ")}, and ${crowd[crowd.length - 1]} Show fewer`,
    );

    fireEvent.click(fewer);
    const again = within(row("To")).getByRole("button", { name: "37 more" });
    await waitFor(() => expect(document.activeElement).toBe(again));
  });

  it("leaves the focus where it was when the list is unfolded by the pointer", async () => {
    // A click does not take the focus, and a button that never had it hands none on.
    const crowd = Array.from({ length: 40 }, (_, at) => `sigma.${at}@example.org`);
    message.mockResolvedValue({ ...DETAILS, to: { shown: crowd, all: 40 } });
    renderReader("42");
    await screen.findByText("Quarterly report");

    fireEvent.click(within(row("To")).getByRole("button", { name: "37 more" }));

    expect(within(row("To")).getByRole("button", { name: "Show fewer" })).toBeTruthy();
    expect(document.activeElement).toBe(document.body);
  });

  it("shows four whole, rather than three and a button standing for one", async () => {
    const four = ["a@example.org", "b@example.org", "c@example.org", "d@example.org"];
    message.mockResolvedValue({ ...DETAILS, to: { shown: four, all: 4 } });
    renderReader("42");
    await screen.findByText("Quarterly report");

    expect(row("To").textContent).toBe(
      "a@example.org, b@example.org, c@example.org, and d@example.org",
    );
    expect(within(row("To")).queryByRole("button")).toBeNull();
  });

  it("counts the people it was not handed, folded and unfolded", async () => {
    // The core hands over a hundred and the number of the rest.
    const hundred = Array.from({ length: 100 }, (_, at) => `sigma.${at}@example.org`);
    message.mockResolvedValue({ ...DETAILS, to: { shown: hundred, all: 10_000 } });
    renderReader("42");
    await screen.findByText("Quarterly report");

    const more = within(row("To")).getByRole("button", { name: "9,997 more" });
    fireEvent.click(more);

    expect(row("To").textContent).toBe(`${hundred.join(", ")}, and 9,900 more Show fewer`);
  });

  it("opens the next message with its list folded", async () => {
    const crowd = Array.from({ length: 40 }, (_, at) => `sigma.${at}@example.org`);
    message.mockResolvedValue({ ...DETAILS, to: { shown: crowd, all: 40 } });
    const { rerenderWith } = renderReaderAgain("42");
    await screen.findByText("Quarterly report");
    fireEvent.click(within(row("To")).getByRole("button", { name: "37 more" }));

    message.mockResolvedValue({
      ...DETAILS,
      messageId: "43",
      subject: "Next quarter",
      to: { shown: crowd, all: 40 },
    });
    rerenderWith("43");
    await screen.findByText("Next quarter");

    expect(within(row("To")).getByRole("button", { name: "37 more" })).toBeTruthy();
  });

  it("sets every address apart in a window that runs right to left", async () => {
    message.mockResolvedValue(DETAILS);
    renderReader("42", "ar");
    await screen.findByText("Quarterly report");

    const to = [row("إلى"), row("نسخة إلى")].flatMap((line) =>
      Array.from(line.querySelectorAll("bdi")),
    );
    expect(to.map((address) => address.textContent)).toEqual([
      "someone@example.com",
      "kappa@example.net",
      "sigma@example.org",
    ]);
  });

  it("names the folders the message sits in, translating the ones with a role", async () => {
    message.mockResolvedValue(DETAILS);
    renderReader("42");

    // One message, two folders: the inbox is named in the reader's language, the folder the user
    // made keeps its own name.
    expect(await screen.findByText("Inbox and Projects 2026")).toBeTruthy();
  });

  it("names the mailbox the message is in above its folders, where the core names one", async () => {
    // With more than one mailbox the folders alone do not say whose they are, and the To line is
    // whatever the sender wrote.
    message.mockResolvedValue({ ...DETAILS, mailbox: "kappa@example.net" });
    renderReader("42");

    await screen.findByText("Inbox and Projects 2026");
    expect(row("Mailbox").textContent).toBe("kappa@example.net");
    // Set apart, so an address in another script keeps its own direction.
    expect(row("Mailbox").querySelector("bdi")?.textContent).toBe(
      "kappa@example.net",
    );
    const terms = Array.from(
      document.querySelectorAll("dt"),
      (term) => term.textContent,
    );
    expect(terms.slice(-2)).toEqual(["Mailbox", "In folders"]);
  });

  it("names no mailbox where the core names none, as with only one", async () => {
    message.mockResolvedValue(DETAILS);
    renderReader("42");

    await screen.findByText("Inbox and Projects 2026");
    expect(() => row("Mailbox")).toThrow();
  });

  it("keeps a folder's own name in its own direction in a window that runs right to left", async () => {
    // `Projects 2026` inside an Arabic list keeps its order, and the list is joined around the names
    // rather than through them.
    message.mockResolvedValue(DETAILS);
    renderReader("42", "ar");

    const folders = await screen.findByText(
      (_, element) =>
        element?.tagName === "DD" &&
        (element.textContent ?? "").includes("Projects 2026"),
    );
    expect(folders.textContent).toContain("\u2068Projects 2026\u2069");
  });

  it("puts the body in a frame of its own rather than in this window", async () => {
    // The reader shows what the index holds and hands the body to a frame that is allowed
    // nothing. What it must never do is render a message in the window that holds IPC.
    message.mockResolvedValue(DETAILS);
    renderReader("42");

    await screen.findByText("Inbox and Projects 2026");

    const frame = await screen.findByTitle(/message body/i);
    expect(frame.getAttribute("sandbox")).toBe("");
  });

  it("keeps a few lines of the message in a small window, and scrolls the pane for the rest", async () => {
    // The frame alone has no height of its own. Above it stands the header and under it a row for
    // each file, and a pane they fill would leave the message nothing, with nothing to scroll to.
    message.mockResolvedValue(DETAILS);

    renderReader("42");

    const frame = await screen.findByTitle(/message body/i);
    expect(frame.className).toContain("min-h-40");
    expect(frame.closest("article")?.className).toContain("overflow-auto");
  });

  it("says so when the message is no longer in the index", async () => {
    message.mockResolvedValue(null);
    renderReader("42");

    expect(
      await screen.findByText("This message is no longer in the local index"),
    ).toBeTruthy();
  });

  it("explains a failure in the interface language", async () => {
    message.mockRejectedValue({
      code: "storageUnavailable",
      message: "",
      path: null,
    });
    renderReader("42", "ru");

    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(
      screen.getByText("Не удалось открыть локальную базу данных"),
    ).toBeTruthy();
  });

  it("reads the message again when another one is opened", async () => {
    message.mockResolvedValue(DETAILS);
    const { rerender } = render(
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" />
      </I18nProvider>,
    );
    await screen.findByText("Quarterly report");

    message.mockResolvedValue({
      ...DETAILS,
      messageId: "43",
      subject: "Another one",
    });
    rerender(
      <I18nProvider initial="en">
        <MessageReader messageId="43" folderId="1" />
      </I18nProvider>,
    );

    expect(await screen.findByText("Another one")).toBeTruthy();
    expect(message).toHaveBeenLastCalledWith("43");
  });

  it("asks nowhere it could go until somebody opens the menu", async () => {
    message.mockResolvedValue(DETAILS);
    renderReader("42");
    await screen.findByRole("heading", { level: 1 });

    expect(tree).not.toHaveBeenCalled();
  });

  it("offers the folders that take messages, and not the one it is in", async () => {
    message.mockResolvedValue(DETAILS);
    renderReader("42");
    await screen.findByRole("heading", { level: 1 });

    fireEvent.pointerDown(screen.getByRole("button", { name: "Move to…" }), {
      button: 0,
      ctrlKey: false,
    });

    const work = await screen.findByRole("menuitem", { name: "Work" });
    // The server's own name keeps its own direction, as it does in the tree.
    expect(within(work).getByText("Work").getAttribute("dir")).toBe("auto");
    // The folder it is already in, and the one an account writes into rather than files into.
    expect(screen.queryByRole("menuitem", { name: "Inbox" })).toBeNull();
    expect(screen.queryByRole("menuitem", { name: "Sent" })).toBeNull();
  });

  it("says why when the folders cannot be read, rather than that there is nowhere to go", async () => {
    tree.mockRejectedValueOnce({
      code: "storageUnavailable",
      message: "",
      path: null,
    });
    message.mockResolvedValue(DETAILS);
    renderReader("42");
    await screen.findByRole("heading", { level: 1 });

    fireEvent.pointerDown(screen.getByRole("button", { name: "Move to…" }), {
      button: 0,
      ctrlKey: false,
    });

    const said = await screen.findByRole("menuitem");
    expect(said.textContent).not.toBe("");
    expect(said.textContent).not.toBe("No other folder takes messages");
  });

  it.each([
    ["Ways to forward", "Forward as attachment"],
    ["Move to…", "Work"],
  ])(
    "sizes the menu behind %s to its longest line rather than to its button",
    async (button, item) => {
      message.mockResolvedValue(DETAILS);
      renderReader("42");
      await screen.findByRole("heading", { level: 1 });

      fireEvent.pointerDown(screen.getByRole("button", { name: button }), {
        button: 0,
        ctrlKey: false,
      });
      const menu = (
        await screen.findByRole("menuitem", { name: item })
      ).closest('[role="menu"]');
      if (!(menu instanceof HTMLElement)) throw new Error("no menu around it");

      // Nothing is laid out here, so the test holds what decides the width: not the button's,
      // at which a line of the menu breaks in two, but the longest line's, up to the room beside it.
      const sizing = menu.className.split(/\s+/);
      expect(sizing).not.toContain("w-(--radix-dropdown-menu-trigger-width)");
      expect(sizing).toContain("w-auto");
      expect(sizing).toContain(
        "max-w-(--radix-dropdown-menu-content-available-width)",
      );
    },
  );

  it("files the message in the folder that was chosen", async () => {
    const onFiled = vi.fn();
    message.mockResolvedValue(DETAILS);
    render(
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" onFiled={onFiled} />
      </I18nProvider>,
    );
    await screen.findByRole("heading", { level: 1 });

    fireEvent.pointerDown(screen.getByRole("button", { name: "Move to…" }), {
      button: 0,
      ctrlKey: false,
    });
    fireEvent.click(await screen.findByRole("menuitem", { name: "Work" }));

    await waitFor(() => expect(moving).toHaveBeenCalledWith("42", "1", "8"));
    await waitFor(() =>
      expect(onFiled).toHaveBeenCalledWith({
        messageId: "42",
        folderId: "1",
        what: "moved",
      }),
    );
  });

  it("files a message where the account keeps finished mail, in the folder it is read in", async () => {
    // Which folder the archive is, is the core's business; what this sends is where the message is
    // now.
    message.mockResolvedValue(DETAILS);
    renderReader("42");
    await screen.findByText("Quarterly report");

    fireEvent.click(screen.getByRole("button", { name: "Archive" }));

    await waitFor(() => expect(archiving).toHaveBeenCalledWith("42", "1"));
  });

  it.each([
    ["an account that marks no folder for archiving", null],
    ["the folder archiving files into, as All Mail is on Gmail", "1"],
  ])("greys Archive in %s", async (_where, archive) => {
    message.mockResolvedValue({ ...DETAILS, archive });
    renderReader("42");
    await screen.findByText("Quarterly report");

    const button = screen.getByRole("button", { name: "Archive" });
    expect((button as HTMLButtonElement).disabled).toBe(true);
  });

  it("offers Archive in an inbox whose account archives into all its mail, as Gmail does", async () => {
    message.mockResolvedValue({
      ...DETAILS,
      placements: [
        { folderId: "1", folderName: "INBOX", folderRole: "inbox" },
        { folderId: "31", folderName: "[Gmail]/All Mail", folderRole: "allMail" },
      ],
      archive: "31",
    });
    renderReader("42");
    await screen.findByText("Quarterly report");

    fireEvent.click(screen.getByRole("button", { name: "Archive" }));

    await waitFor(() => expect(archiving).toHaveBeenCalledWith("42", "1"));
  });

  describe("the keys that file the message being read", () => {
    const aWhile = () => new Promise((resolve) => setTimeout(resolve, 20));

    /** The reader beside a list that has the focus, and a way to press a key in the window. */
    async function reading(
      details: MessageDetailsDto = DETAILS,
      folderId: string | null = "1",
    ) {
      message.mockImplementation(async (messageId) => ({
        ...details,
        messageId,
        subject: `About ${messageId}`,
      }));
      let messageId = "42";
      let readFrom = folderId;
      let asked: Asked | null = null;
      const drawn = () => (
        <I18nProvider initial="en">
          <div role="listbox" tabIndex={0} />
          <MessageReader messageId={messageId} folderId={readFrom} asked={asked} />
        </I18nProvider>
      );
      const view = render(drawn());
      await screen.findByText("About 42");
      const list = screen.getByRole("listbox");
      act(() => list.focus());
      return {
        list,
        press: (what: Asked["what"]) => {
          asked = { what };
          view.rerender(drawn());
        },
        open: async (another: string) => {
          messageId = another;
          view.rerender(drawn());
          await screen.findByText(`About ${another}`);
        },
        /** The same message, read from this folder from now on. */
        from: (folder: string) => {
          readFrom = folder;
          view.rerender(drawn());
        },
      };
    }

    it("archives it, as its button does", async () => {
      const { press } = await reading();

      press("archive");

      await waitFor(() => expect(archiving).toHaveBeenCalledWith("42", "1"));
      expect(archiving).toHaveBeenCalledTimes(1);
    });

    it.each([
      ["an account that marks no folder for archiving", null],
      ["the folder archiving files into, as All Mail is on Gmail", "1"],
    ])("archives nothing in %s, where the button is greyed", async (_where, archive) => {
      const { press } = await reading({ ...DETAILS, archive });

      press("archive");
      await act(aWhile);

      expect(archiving).not.toHaveBeenCalled();
    });

    it("opens the menu of folders, where the first letters of a name find it and Enter moves there", async () => {
      const { press } = await reading();
      expect(screen.queryByRole("menu")).toBeNull();

      press("moveTo");
      const work = await screen.findByRole("menuitem", { name: "Work" });
      const menu = screen.getByRole("menu");
      await waitFor(() =>
        expect(menu.contains(document.activeElement)).toBe(true),
      );
      fireEvent.keyDown(document.activeElement ?? menu, { key: "w" });
      await waitFor(() => expect(document.activeElement).toBe(work));
      fireEvent.keyDown(work, { key: "Enter" });

      await waitFor(() => expect(moving).toHaveBeenCalledWith("42", "1", "8"));
      expect(moving).toHaveBeenCalledTimes(1);
    });

    it("gives the focus back to where it was once the menu the key opened is closed", async () => {
      const { list, press } = await reading();

      press("moveTo");
      const work = await screen.findByRole("menuitem", { name: "Work" });
      await waitFor(() => expect(document.activeElement).not.toBe(list));
      fireEvent.keyDown(work, { key: "Escape" });

      await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
      await waitFor(() => expect(document.activeElement).toBe(list));
      expect(moving).not.toHaveBeenCalled();
    });

    it("gives it to its button where the button opened it, even after a key did", async () => {
      const { list, press } = await reading();
      press("moveTo");
      const first = await screen.findByRole("menuitem", { name: "Work" });
      fireEvent.keyDown(first, { key: "Escape" });
      await waitFor(() => expect(document.activeElement).toBe(list));

      const button = screen.getByRole("button", { name: "Move to…" });
      fireEvent.pointerDown(button, { button: 0, ctrlKey: false });
      const again = await screen.findByRole("menuitem", { name: "Work" });
      fireEvent.keyDown(again, { key: "Escape" });

      await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
      await waitFor(() => expect(document.activeElement).toBe(button));
    });

    it("closes the menu with the message it was opened for", async () => {
      const { press, open } = await reading();
      press("moveTo");
      await screen.findByRole("menuitem", { name: "Work" });

      await open("43");

      await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
      await act(aWhile);
      expect(screen.queryByRole("menu")).toBeNull();
    });

    it("opens no menu for a message read from no folder, nor later once it is read from one", async () => {
      const { press, from } = await reading(DETAILS, null);

      press("moveTo");
      press("archive");
      await act(aWhile);
      expect(screen.queryByRole("menu")).toBeNull();
      expect(tree).not.toHaveBeenCalled();
      expect(archiving).not.toHaveBeenCalled();

      from("1");
      await screen.findByRole("button", { name: "Move to…" });
      await act(aWhile);
      expect(screen.queryByRole("menu")).toBeNull();
    });

    it("opens no menu while the message is being filed", async () => {
      archiving.mockReturnValue(new Promise(() => {}));
      const { press } = await reading();
      press("archive");
      await waitFor(() => expect(archiving).toHaveBeenCalledTimes(1));

      press("moveTo");
      press("archive");
      await act(aWhile);

      expect(screen.queryByRole("menu")).toBeNull();
      expect(archiving).toHaveBeenCalledTimes(1);
    });

    it.each(["nextUnread", "previousUnread"] as const)(
      "does nothing for %s, which is the list's to answer",
      async (what) => {
        const { press } = await reading();

        press(what);
        await act(aWhile);

        expect(screen.queryByRole("menu")).toBeNull();
        for (const did of [archiving, moving, deleting, asking, forwarding])
          expect(did).not.toHaveBeenCalled();
      },
    );
  });

  it("throws a message away in the sense that can be taken back", async () => {
    // Not `permanently`: a person pressing the bin means the trash, and the difference is whether
    // they can have it back.
    message.mockResolvedValue(DETAILS);
    renderReader("42");
    await screen.findByText("Quarterly report");

    fireEvent.click(screen.getByRole("button", { name: "Move to trash" }));

    await waitFor(() =>
      expect(deleting).toHaveBeenCalledWith("42", "1", false),
    );
  });

  describe("in the trash", () => {
    const IN_THE_TRASH: MessageDetailsDto = {
      ...DETAILS,
      placements: [{ folderId: "1", folderName: "Trash", folderRole: "trash" }],
    };

    function renderInTheTrash() {
      const onFiled = vi.fn();
      message.mockResolvedValue(IN_THE_TRASH);
      render(
        <I18nProvider initial="en">
          <MessageReader messageId="42" folderId="1" onFiled={onFiled} />
        </I18nProvider>,
      );
      return { onFiled };
    }

    it("offers to delete it for good, and keeps it when the answer is no", async () => {
      const { onFiled } = renderInTheTrash();
      await screen.findByText("Quarterly report");

      expect(
        screen.queryByRole("button", { name: "Move to trash" }),
      ).toBeNull();
      fireEvent.click(screen.getByRole("button", { name: "Delete for good…" }));
      expect(
        await screen.findByRole("alertdialog", {
          name: "Delete this message for good?",
        }),
      ).toBeTruthy();
      fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

      await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
      expect(deleting).not.toHaveBeenCalled();
      expect(onFiled).not.toHaveBeenCalled();
      // Asked, and answered: the button is the button again.
      await waitFor(() =>
        expect(
          (
            screen.getByRole("button", {
              name: "Delete for good…",
            }) as HTMLButtonElement
          ).disabled,
        ).toBe(false),
      );
    });

    it("deletes it for good once that is the answer, and says it cannot come back", async () => {
      deleting.mockResolvedValue(true);
      const { onFiled } = renderInTheTrash();
      await screen.findByText("Quarterly report");

      fireEvent.click(screen.getByRole("button", { name: "Delete for good…" }));
      // The dialog's own button: everything behind the question is out of reach while it is up.
      await screen.findByRole("alertdialog");
      fireEvent.click(screen.getByRole("button", { name: "Delete for good" }));

      await waitFor(() =>
        expect(deleting).toHaveBeenCalledWith("42", "1", true),
      );
      await waitFor(() =>
        expect(onFiled).toHaveBeenCalledWith({
          messageId: "42",
          folderId: "1",
          what: "erased",
        }),
      );
    });
  });

  it("says so in the reader's language when there is nowhere to file it", async () => {
    archiving.mockRejectedValue({
      code: "folderCannotReceive",
      message: "This account has no archive folder.",
      path: null,
    });
    message.mockResolvedValue(DETAILS);
    renderReader("42", "ru");
    await screen.findByText("Quarterly report");

    fireEvent.click(screen.getByRole("button", { name: "В архив" }));

    expect(await screen.findByRole("alert")).toBeTruthy();
  });

  it("hands the filing to the workspace rather than saying anything about it here", async () => {
    // The line that says what happened lives under the list: by the time anybody reads it, this
    // pane has moved on to the next message and would be talking about mail nobody can see.
    message.mockResolvedValue(DETAILS);
    const filed = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" onFiled={filed} />
      </I18nProvider>,
    );
    await screen.findByText("Quarterly report");

    fireEvent.click(screen.getByRole("button", { name: "Archive" }));

    await waitFor(() =>
      expect(filed).toHaveBeenCalledWith({
        messageId: "42",
        folderId: "1",
        what: "archived",
      }),
    );
    expect(screen.queryByText("Moved to the archive")).toBeNull();
    expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
  });

  it("files once however fast the button is clicked twice", async () => {
    // The buttons keep their place while the message under them changes, and it changes within a
    // frame of the first click. The second click would otherwise file a message nobody has seen.
    message.mockResolvedValue(DETAILS);
    const filed = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" onFiled={filed} />
      </I18nProvider>,
    );
    await screen.findByText("Quarterly report");

    const archive = screen.getByRole("button", { name: "Archive" });
    archiving.mockClear();
    fireEvent.click(archive);
    fireEvent.click(archive);

    await waitFor(() => expect(filed).toHaveBeenCalled());
    expect(archiving).toHaveBeenCalledTimes(1);
  });

  it("offers saving as an icon that still answers to a name", async () => {
    // An icon with no name is a button nobody using a screen reader can find, and a hint that
    // only appears on hover is no name at all. The word stays, as the button's own name.
    message.mockResolvedValue(DETAILS);
    renderReader("42");
    await screen.findByText("Quarterly report");

    const button = screen.getByRole("button", { name: "Save as file" });

    expect(button.textContent).toBe("");
    expect(button.querySelector("svg")).toBeTruthy();
  });

  it("asks to save by naming the message and nothing else", async () => {
    // A path from here is the one thing that must never happen: whatever gets a foothold in this
    // window would then be able to write wherever the person can.
    message.mockResolvedValue(DETAILS);
    renderReader("42");
    await screen.findByText("Quarterly report");

    fireEvent.click(screen.getByRole("button", { name: "Save as file" }));

    expect(save).toHaveBeenCalledWith("42");
    expect(save.mock.calls[0]).toHaveLength(1);
  });

  it("says what the file ended up being called", async () => {
    message.mockResolvedValue(DETAILS);
    renderReader("42");
    await screen.findByText("Quarterly report");

    fireEvent.click(screen.getByRole("button", { name: "Save as file" }));

    expect(
      await screen.findByText("Saved as Quarterly report.eml"),
    ).toBeTruthy();
  });

  it("says nothing when the person closes the panel", async () => {
    // Deciding not to save is an answer. Reporting it back would be telling somebody what they
    // just did.
    message.mockResolvedValue(DETAILS);
    save.mockResolvedValue({ name: null });
    renderReader("42");
    await screen.findByText("Quarterly report");

    fireEvent.click(screen.getByRole("button", { name: "Save as file" }));

    await screen.findByRole("button", { name: "Save as file" });
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.queryByText(/Saved as/)).toBeNull();
  });

  it("shows a failure in the reader's language rather than the core's", async () => {
    message.mockResolvedValue(DETAILS);
    save.mockRejectedValue({
      code: "fileNotWritten",
      message: "The file could not be written where it was asked to go.",
      path: null,
    });
    renderReader("42", "ru");
    await screen.findByText("Quarterly report");

    fireEvent.click(screen.getByRole("button", { name: "Сохранить в файл" }));

    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(
      screen.getByText("Файл не удалось сохранить в выбранное место"),
    ).toBeTruthy();
  });

  it("forgets what was saved when another message is opened", async () => {
    // The line says something about the message that was open, and this is a different message.
    message.mockResolvedValue(DETAILS);
    const { rerender } = render(
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" />
      </I18nProvider>,
    );
    await screen.findByText("Quarterly report");
    fireEvent.click(screen.getByRole("button", { name: "Save as file" }));
    await screen.findByText("Saved as Quarterly report.eml");

    message.mockResolvedValue({
      ...DETAILS,
      messageId: "43",
      subject: "Another one",
    });
    rerender(
      <I18nProvider initial="en">
        <MessageReader messageId="43" folderId="1" />
      </I18nProvider>,
    );

    await screen.findByText("Another one");
    expect(screen.queryByText(/Saved as/)).toBeNull();
  });

  it("answers the message with everything an answer needs", async () => {
    message.mockResolvedValue(DETAILS);
    const { onReply } = renderReader("42");
    await screen.findByText("Quarterly report");

    fireEvent.click(screen.getByRole("button", { name: "Reply" }));

    // Who it goes to is asked for, not worked out here: taking the person's own addresses out of
    // an answer is one rule and it lives in the domain.
    await waitFor(() => expect(asking).toHaveBeenCalledWith("42", false));
    await waitFor(() =>
      expect(onReply).toHaveBeenCalledWith({
        to: "zeta@example.com",
        cc: "",
        subject: "Re: Quarterly report",
        answering: "quarterly@example.com",
        chain: ["kickoff@example.com", "agenda@example.com"],
        fromAccount: "acc-1",
        body: "",
      }),
    );
  });

  it("answers everybody as a different question, not the same one", async () => {
    asking.mockResolvedValue({
      to: ["zeta@example.com", "kappa@example.net"],
      cc: ["sigma@example.org"],
      quoted: "",
    });
    message.mockResolvedValue(DETAILS);
    const { onReply } = renderReader("42");
    await screen.findByText("Quarterly report");

    fireEvent.click(screen.getByRole("button", { name: "Reply to everybody" }));

    await waitFor(() => expect(asking).toHaveBeenCalledWith("42", true));
    await waitFor(() =>
      expect(onReply).toHaveBeenCalledWith(
        expect.objectContaining({
          to: "zeta@example.com, kappa@example.net",
          cc: "sigma@example.org",
        }),
      ),
    );
  });

  it("does not offer answering everybody on a message addressed to one person", async () => {
    // The two answers would be the same message, and offering both invites the one that adds
    // nothing.
    message.mockResolvedValue({ ...DETAILS, addressedToMore: false });
    renderReader("42");
    await screen.findByText("Quarterly report");

    expect(screen.getByRole("button", { name: "Reply" })).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: "Reply to everybody" }),
    ).toBeNull();
  });

  it("says so when it cannot work out who the answer goes to", async () => {
    // Pressing a button and getting nothing is the failure a person cannot act on.
    asking.mockRejectedValue({
      code: "storageUnavailable",
      message: "The local index is unavailable.",
      path: null,
    });
    message.mockResolvedValue(DETAILS);
    const { onReply } = renderReader("42");
    await screen.findByText("Quarterly report");

    fireEvent.click(screen.getByRole("button", { name: "Reply" }));

    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(onReply).not.toHaveBeenCalled();
  });

  it("asks once however fast the button is clicked twice", async () => {
    message.mockResolvedValue(DETAILS);
    renderReader("42");
    await screen.findByText("Quarterly report");

    const reply = screen.getByRole("button", { name: "Reply" });
    fireEvent.click(reply);
    fireEvent.click(reply);

    await waitFor(() => expect(asking).toHaveBeenCalled());
    expect(asking).toHaveBeenCalledTimes(1);
  });

  it("offers answering as an icon that still answers to a name", async () => {
    message.mockResolvedValue(DETAILS);
    renderReader("42", "ru");
    await screen.findByText("Quarterly report");

    // Not the key: a button labelled `reading.reply` is what a missing translation looks like on
    // the screen, and it reads that way to a screen reader too.
    expect(screen.getByRole("button", { name: "Ответить" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Ответить всем" })).toBeTruthy();
  });

  it("says nothing to a window that is not listening for an answer", async () => {
    message.mockResolvedValue(DETAILS);
    render(
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" />
      </I18nProvider>,
    );
    await screen.findByText("Quarterly report");

    // The button is there whether or not anybody wants to hear about it, and pressing it must not
    // take the pane down with it.
    fireEvent.click(screen.getByRole("button", { name: "Reply" }));
    await waitFor(() => expect(asking).toHaveBeenCalled());
    expect(screen.getByText("Quarterly report")).toBeTruthy();
  });

  it("passes the message on with what it says and the files it carries", async () => {
    message.mockResolvedValue(DETAILS);
    const onForward = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" onForward={onForward} />
      </I18nProvider>,
    );
    await screen.findByText("Quarterly report");

    fireEvent.click(screen.getByRole("button", { name: "Forward" }));

    await waitFor(() => expect(onForward).toHaveBeenCalledTimes(1));
    expect(forwarding).toHaveBeenCalledWith("42", false);
    const forward = onForward.mock.calls[0]?.[0];
    expect(forward).toMatchObject({
      to: "",
      cc: "",
      subject: "Fwd: Quarterly report",
      answering: null,
      chain: [],
      fromAccount: "acc-1",
      files: [{ token: "t1", name: "report.pdf", bytes: "2048" }],
      leftBehind: [],
      original: null,
    });
    expect(forward.body).toContain(
      "---------- Forwarded message ----------\nFrom: Zeta Quorin <zeta@example.com>",
    );
    expect(forward.body).toContain("To: kappa@example.net");
    expect(forward.body.endsWith("\n\nThe figures for the quarter.")).toBe(true);
    expect(lettingGo).not.toHaveBeenCalled();
  });

  it("passes the message on when the window says the key was pressed", async () => {
    message.mockResolvedValue(DETAILS);
    const onForward = vi.fn();
    const reader = (asked: Asked | null) => (
      <I18nProvider initial="en">
        <MessageReader
          messageId="42"
          folderId="1"
          onForward={onForward}
          asked={asked}
        />
      </I18nProvider>
    );
    const { rerender } = render(reader(null));
    await screen.findByText("Quarterly report");
    expect(forwarding).not.toHaveBeenCalled();

    rerender(reader({ what: "forward" }));

    await waitFor(() => expect(onForward).toHaveBeenCalledTimes(1));
    expect(forwarding).toHaveBeenCalledWith("42", false);
  });

  it("asks once when the key is pressed again before the first answer", async () => {
    // A held key repeats, and a key never reaches the button that shuts while the core is
    // asked: two composers would open, the second over the first.
    forwarding.mockReturnValue(new Promise(() => {}));
    message.mockResolvedValue(DETAILS);
    const reader = (asked: Asked | null) => (
      <I18nProvider initial="en">
        <MessageReader
          messageId="42"
          folderId="1"
          onForward={vi.fn()}
          asked={asked}
        />
      </I18nProvider>
    );
    const { rerender } = render(reader(null));
    await screen.findByText("Quarterly report");

    rerender(reader({ what: "forward" }));
    await waitFor(() => expect(forwarding).toHaveBeenCalledTimes(1));
    rerender(reader({ what: "forward" }));
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(forwarding).toHaveBeenCalledTimes(1);
  });

  it("takes a key pressed while the next message is on its way as about nothing, not the one before", async () => {
    // The message on screen is the one a key is about. The answer of the one before used to wait
    // in the ref until the next was drawn, and a key pressed meanwhile answered a message nobody
    // was looking at any more.
    message.mockResolvedValueOnce(DETAILS);
    message.mockReturnValueOnce(new Promise(() => {}));
    const onForward = vi.fn();
    const onReply = vi.fn();
    const reader = (messageId: string, asked: Asked | null) => (
      <I18nProvider initial="en">
        <MessageReader
          messageId={messageId}
          folderId="1"
          onReply={onReply}
          onForward={onForward}
          asked={asked}
        />
      </I18nProvider>
    );
    const { rerender } = render(reader("42", null));
    await screen.findByText("Quarterly report");

    rerender(reader("43", null));
    await screen.findByText("Fetching the message…");
    rerender(reader("43", { what: "answer" }));
    rerender(reader("43", { what: "forward" }));
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(forwarding).not.toHaveBeenCalled();
    expect(asking).not.toHaveBeenCalled();
  });

  it("answers everybody on the message when the window asks by key", async () => {
    message.mockResolvedValue(DETAILS);
    asking.mockReturnValue(new Promise(() => {}));
    const reader = (asked: Asked) => (
      <I18nProvider initial="en">
        <MessageReader
          messageId="42"
          folderId="1"
          onReply={() => {}}
          asked={asked}
        />
      </I18nProvider>
    );
    const { rerender } = render(reader({ what: "answer" }));
    await screen.findByText("Quarterly report");
    // Nothing on the first drawing: a press it was drawn with is one answered before it was.
    expect(asking).not.toHaveBeenCalled();

    rerender(reader({ what: "answerAll" }));

    await waitFor(() => expect(asking).toHaveBeenCalledWith("42", true));
  });

  it("throws the message away when the window asks by key", async () => {
    message.mockResolvedValue(DETAILS);
    deleting.mockReturnValue(new Promise(() => {}));
    const reader = (asked: Asked | null) => (
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" asked={asked} />
      </I18nProvider>
    );
    const { rerender } = render(reader(null));
    await screen.findByText("Quarterly report");
    expect(deleting).not.toHaveBeenCalled();

    rerender(reader({ what: "throwAway" }));

    await waitFor(() =>
      expect(deleting).toHaveBeenCalledWith("42", "1", false),
    );
    expect(deleting).toHaveBeenCalledTimes(1);
  });

  describe("junk", () => {
    const reader = (over: Partial<ComponentProps<typeof MessageReader>>) => (
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" {...over} />
      </I18nProvider>
    );
    const button = (name: string) =>
      screen.getByRole("button", { name }) as HTMLButtonElement;

    it("takes the message there, and says that it was", async () => {
      message.mockResolvedValue(DETAILS);
      const onFiled = vi.fn();
      render(reader({ onFiled }));
      await screen.findByText("Quarterly report");
      expect(screen.queryByRole("button", { name: "Not junk" })).toBeNull();

      fireEvent.click(button("Move to junk"));

      const read = { messageId: "42", folderId: "1" };
      await waitFor(() => expect(junking).toHaveBeenCalledWith([read], true));
      await waitFor(() =>
        expect(onFiled).toHaveBeenCalledWith({ ...read, what: "junked" }),
      );
    });

    it("lets the message go to the inbox where it is read in junk, still on its way in or not", async () => {
      // On its way into junk the message has no copy there yet, and it is read there all the same.
      message.mockResolvedValue(DETAILS);
      const onFiled = vi.fn();
      render(reader({ folderId: "6", onFiled }));
      await screen.findByText("Quarterly report");
      expect(screen.queryByRole("button", { name: "Move to junk" })).toBeNull();

      fireEvent.click(button("Not junk"));

      const read = { messageId: "42", folderId: "6" };
      await waitFor(() => expect(junking).toHaveBeenCalledWith([read], false));
      await waitFor(() =>
        expect(onFiled).toHaveBeenCalledWith({ ...read, what: "unjunked" }),
      );
    });

    it.each([
      ["to junk", "1", true],
      ["out of junk", "6", false],
    ])("is what the key asks, %s, once a press", async (_where, folderId, to) => {
      message.mockResolvedValue(DETAILS);
      const { rerender } = render(reader({ folderId }));
      await screen.findByText("Quarterly report");
      const asked: Asked = { what: "junk" };

      rerender(reader({ folderId, asked }));
      rerender(reader({ folderId, asked }));

      await waitFor(() =>
        expect(junking).toHaveBeenCalledWith([{ messageId: "42", folderId }], to),
      );
      expect(junking).toHaveBeenCalledTimes(1);
    });

    it("is greyed where the server marks no folder for it, and the key does nothing there", async () => {
      message.mockResolvedValue({ ...DETAILS, junk: [] });
      const { rerender } = render(reader({}));
      await screen.findByText("Quarterly report");
      expect(button("Move to junk").disabled).toBe(true);

      // The call follows the press by a moment, so nothing asked is said once it has passed.
      await act(async () => rerender(reader({ asked: { what: "junk" } })));

      expect(junking).not.toHaveBeenCalled();
    });

    it("is told of as nothing where the core moved nothing, and is offered again", async () => {
      message.mockResolvedValue(DETAILS);
      junking.mockResolvedValue([]);
      const onFiled = vi.fn();
      render(reader({ onFiled }));
      await screen.findByText("Quarterly report");

      fireEvent.click(button("Move to junk"));
      expect(button("Move to junk").disabled).toBe(true);

      await waitFor(() => expect(button("Move to junk").disabled).toBe(false));
      expect(junking).toHaveBeenCalledTimes(1);
      expect(onFiled).not.toHaveBeenCalled();
    });

    it("says why when the core refuses, and is offered again", async () => {
      message.mockResolvedValue(DETAILS);
      junking.mockRejectedValue({ code: "noJunk", message: "", path: null });
      const onFiled = vi.fn();
      render(reader({ onFiled }));
      await screen.findByText("Quarterly report");

      fireEvent.click(button("Move to junk"));

      expect(
        await screen.findByText(
          "Lyonoyl Mail cannot tell which folder is for junk, so it moved nothing",
        ),
      ).toBeTruthy();
      expect(onFiled).not.toHaveBeenCalled();
      expect(button("Move to junk").disabled).toBe(false);
    });

    it("is left alone while the message is being filed", async () => {
      message.mockResolvedValue(DETAILS);
      archiving.mockReturnValueOnce(new Promise(() => {}));
      const { rerender } = render(reader({}));
      await screen.findByText("Quarterly report");
      fireEvent.click(button("Archive"));
      expect(button("Move to junk").disabled).toBe(true);

      // The call follows the press by a moment, so nothing asked is said once it has passed.
      await act(async () => rerender(reader({ asked: { what: "junk" } })));

      expect(junking).not.toHaveBeenCalled();
    });
  });

  describe("the flag", () => {
    const reader = (over: Partial<ComponentProps<typeof MessageReader>>) => (
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" {...over} />
      </I18nProvider>
    );

    it("goes by the folder the message is read in until the list has said, and by the list after", async () => {
      // A flag is on the copy in a folder: the one on the copy in the other says nothing of this.
      message.mockResolvedValue({ ...DETAILS, flaggedIn: ["7"] });
      const { rerender } = render(reader({ folderId: "1" }));
      await screen.findByRole("button", { name: "Flag" });

      rerender(reader({ folderId: "7" }));
      expect(screen.getByRole("button", { name: "Unflag" })).toBeTruthy();

      // Unflagged since the message was read, here or on another device.
      rerender(reader({ folderId: "7", flagged: false }));
      expect(screen.getByRole("button", { name: "Flag" })).toBeTruthy();
    });

    it("is put on by the button and taken off by the key, where the message is read", async () => {
      message.mockResolvedValue(DETAILS);
      const onFlag = vi.fn();
      const { rerender } = render(reader({ onFlag, flagged: false }));

      fireEvent.click(await screen.findByRole("button", { name: "Flag" }));

      const read = { messageId: "42", folderId: "1" };
      expect(onFlag.mock.calls).toEqual([[{ ...read, flagged: true }]]);

      rerender(reader({ onFlag, flagged: true }));
      rerender(reader({ onFlag, flagged: true, asked: { what: "flag" } }));

      expect(onFlag).toHaveBeenCalledTimes(2);
      expect(onFlag).toHaveBeenLastCalledWith({ ...read, flagged: false });
    });

    it("looks as every other button does until there is a flag, and is red while there is", async () => {
      message.mockResolvedValue(DETAILS);
      const look = (name: string) =>
        screen.getByRole("button", { name }).querySelector("svg")!.classList;
      const { rerender } = render(reader({ flagged: false }));
      await screen.findByRole("button", { name: "Flag" });

      const plain = [...look("Archive")].filter((one) => !/archive/.test(one));
      expect([...look("Flag")].filter((one) => !/flag/.test(one))).toEqual(plain);
      expect(look("Flag").contains("text-flag")).toBe(false);

      rerender(reader({ flagged: true }));
      expect(look("Unflag").contains("text-flag")).toBe(true);
      expect(look("Unflag").contains("fill-current")).toBe(true);

      rerender(reader({ flagged: false }));
      expect(look("Flag").contains("text-flag")).toBe(false);
    });

    it("is asked of nothing by the key until the message is on the screen", async () => {
      message.mockReturnValue(new Promise(() => {}));
      const onFlag = vi.fn();
      const { rerender } = render(reader({ onFlag }));

      rerender(reader({ onFlag, asked: { what: "flag" } }));

      expect(onFlag).not.toHaveBeenCalled();
    });

    it("is neither offered nor put on by the key for a message in no folder", async () => {
      message.mockResolvedValue(DETAILS);
      const onFlag = vi.fn();
      const { rerender } = render(reader({ onFlag, folderId: null }));
      await screen.findByText("Quarterly report");

      rerender(reader({ onFlag, folderId: null, asked: { what: "flag" } }));

      expect(screen.queryByRole("button", { name: "Flag" })).toBeNull();
      expect(onFlag).not.toHaveBeenCalled();
    });

    it("is left alone while the message is being filed", async () => {
      // On its way out of the folder: the flag would be asked of a copy already leaving it.
      message.mockResolvedValue(DETAILS);
      archiving.mockReturnValueOnce(new Promise(() => {}));
      const onFlag = vi.fn();
      const { rerender } = render(reader({ onFlag }));
      fireEvent.click(await screen.findByRole("button", { name: "Archive" }));

      const button = screen.getByRole("button", { name: "Flag" });
      expect((button as HTMLButtonElement).disabled).toBe(true);
      rerender(reader({ onFlag, asked: { what: "flag" } }));

      expect(onFlag).not.toHaveBeenCalled();
    });
  });

  it("says so when the message cannot be read to pass it on", async () => {
    forwarding.mockRejectedValue({
      code: "offline",
      message: "The mail provider cannot be reached.",
      path: null,
    });
    message.mockResolvedValue(DETAILS);
    const onForward = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" onForward={onForward} />
      </I18nProvider>,
    );
    await screen.findByText("Quarterly report");

    fireEvent.click(screen.getByRole("button", { name: "Forward" }));

    expect((await screen.findByRole("alert")).textContent).toBe(
      "The mail server could not be reached",
    );
    expect(onForward).not.toHaveBeenCalled();
    expect(
      screen.getByRole("button", { name: "Forward" }).hasAttribute("disabled"),
    ).toBe(false);
  });

  it("asks once however fast Forward is pressed twice", async () => {
    message.mockResolvedValue(DETAILS);
    renderReader("42");
    await screen.findByText("Quarterly report");

    const forward = screen.getByRole("button", { name: "Forward" });
    fireEvent.click(forward);
    fireEvent.click(forward);

    await waitFor(() => expect(forwarding).toHaveBeenCalled());
    expect(forwarding).toHaveBeenCalledTimes(1);
  });

  it("lets go of the files when nobody is listening for the message passed on", async () => {
    // The core holds them for a composer that will never open, until the application quits.
    forwarding.mockResolvedValue({
      to: [],
      cc: [],
      text: "",
      files: [
        { token: "t1", name: "report.pdf", bytes: "2048" },
        { token: "t2", name: "chart.png", bytes: "512" },
      ],
      leftBehind: [],
      original: "t-original",
    });
    message.mockResolvedValue(DETAILS);
    render(
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" />
      </I18nProvider>,
    );
    await screen.findByText("Quarterly report");

    fireEvent.click(screen.getByRole("button", { name: "Forward" }));

    await waitFor(() => expect(lettingGo).toHaveBeenCalledTimes(3));
    expect(lettingGo).toHaveBeenCalledWith("t1");
    expect(lettingGo).toHaveBeenCalledWith("t2");
    // And the message passed on in its own form, which the core holds the same way.
    expect(lettingGo).toHaveBeenCalledWith("t-original");
  });

  it("lets go of the files when the reader has gone by the time they are held", async () => {
    let answer: (forward: ForwardDto) => void = () => {};
    forwarding.mockReturnValue(
      new Promise((resolve) => {
        answer = resolve;
      }),
    );
    message.mockResolvedValue(DETAILS);
    const onForward = vi.fn();
    const { unmount } = render(
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" onForward={onForward} />
      </I18nProvider>,
    );
    await screen.findByText("Quarterly report");
    fireEvent.click(screen.getByRole("button", { name: "Forward" }));
    await waitFor(() => expect(forwarding).toHaveBeenCalled());

    unmount();
    await act(async () =>
      answer({
        to: [],
        cc: [],
        text: "",
        files: [{ token: "t1", name: "report.pdf", bytes: "2048" }],
        leftBehind: [],
        original: null,
      }),
    );

    await waitFor(() => expect(lettingGo).toHaveBeenCalledWith("t1"));
    expect(onForward).not.toHaveBeenCalled();
  });

  /** Opens the menu of ways to pass a message on, as a pointer does. */
  async function waysToForward() {
    fireEvent.pointerDown(
      screen.getByRole("button", { name: "Ways to forward" }),
      { button: 0, ctrlKey: false },
    );
  }

  it("passes the message on whole from the menu beside Forward, as one file and nothing written", async () => {
    forwarding.mockResolvedValue({
      to: [],
      cc: [],
      text: "",
      files: [{ token: "t9", name: "Quarterly report.eml", bytes: "4096" }],
      leftBehind: [],
      original: null,
    });
    message.mockResolvedValue(DETAILS);
    const onForward = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" onForward={onForward} />
      </I18nProvider>,
    );
    await screen.findByText("Quarterly report");

    await waysToForward();
    fireEvent.click(
      await screen.findByRole("menuitem", { name: "Forward as attachment" }),
    );

    await waitFor(() => expect(onForward).toHaveBeenCalledTimes(1));
    expect(forwarding).toHaveBeenCalledWith("42", true);
    expect(onForward).toHaveBeenCalledWith({
      to: "",
      cc: "",
      subject: "Fwd: Quarterly report",
      body: "",
      answering: null,
      chain: [],
      fromAccount: "acc-1",
      files: [{ token: "t9", name: "Quarterly report.eml", bytes: "4096" }],
      leftBehind: [],
    });
  });

  it("lists every way to forward in the menu, passing on as text among them", async () => {
    message.mockResolvedValue(DETAILS);
    const onForward = vi.fn();
    render(
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" onForward={onForward} />
      </I18nProvider>,
    );
    await screen.findByText("Quarterly report");

    await waysToForward();
    fireEvent.click(await screen.findByRole("menuitem", { name: "Forward" }));

    await waitFor(() => expect(onForward).toHaveBeenCalledTimes(1));
    expect(forwarding).toHaveBeenCalledWith("42", false);
    expect(onForward.mock.calls[0]?.[0].body).toContain(
      "---------- Forwarded message ----------",
    );
  });

  it("offers passing on as an icon that still answers to a name", async () => {
    message.mockResolvedValue(DETAILS);
    renderReader("42", "ru");
    await screen.findByText("Quarterly report");

    expect(screen.getByRole("button", { name: "Переслать" })).toBeTruthy();
  });
});

describe("MessageReader, a mail link followed in the message", () => {
  /** The handler the body registered, so a test can play a link being followed in it. */
  let followed: ((link: LinkAsked) => void) | null = null;
  const MAIL_LINK: LinkAsked = {
    name: "m-1",
    host: "",
    hostAsWritten: null,
    url: "mailto:kappa@example.net",
    tagsRemoved: 0,
    says: null,
    alwaysAsked: false,
    mailto: true,
  };

  beforeEach(() => {
    followed = null;
    onLink.mockImplementation(async (handler) => {
      followed = handler;
      return () => {
        followed = null;
      };
    });
    message.mockResolvedValue({ ...DETAILS, accountId: "acc-2" });
  });

  function readWith(onWrite?: (answer: unknown) => void) {
    render(
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" onWrite={onWrite} />
      </I18nProvider>,
    );
  }

  it("opens a new message from the account the message came to", async () => {
    writingFrom.mockResolvedValue({
      to: ["kappa@example.net"],
      cc: ["sigma@example.org"],
      bcc: ["zeta@example.com"],
      subject: "Tuesday",
      body: "See you",
    });
    const onWrite = vi.fn();
    readWith(onWrite);
    await screen.findByTitle(/message body/i);
    await waitFor(() => expect(followed).not.toBeNull());

    act(() => {
      followed?.(MAIL_LINK);
    });

    await waitFor(() => expect(onWrite).toHaveBeenCalledTimes(1));
    expect(writingFrom).toHaveBeenCalledWith("m-1");
    expect(onWrite).toHaveBeenCalledWith({
      to: "kappa@example.net",
      cc: "sigma@example.org",
      bcc: "zeta@example.com",
      subject: "Tuesday",
      body: "See you",
      answering: null,
      chain: [],
      fromAccount: "acc-2",
    });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("opens nothing when the core no longer holds the link", async () => {
    writingFrom.mockRejectedValue({
      code: "invalidRequest",
      message: "",
      path: null,
    });
    const onWrite = vi.fn();
    readWith(onWrite);
    await screen.findByTitle(/message body/i);
    await waitFor(() => expect(followed).not.toBeNull());

    act(() => {
      followed?.(MAIL_LINK);
    });

    await waitFor(() => expect(writingFrom).toHaveBeenCalledWith("m-1"));
    await act(async () => {});
    expect(onWrite).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("asks about a mail link where nobody takes the new message", async () => {
    readWith(undefined);
    await screen.findByTitle(/message body/i);
    await waitFor(() => expect(followed).not.toBeNull());

    act(() => {
      followed?.(MAIL_LINK);
    });

    expect(await screen.findByRole("dialog")).toBeTruthy();
    expect(writingFrom).not.toHaveBeenCalled();
  });
});

describe("MessageReader, printing", () => {
  beforeEach(() => {
    printing.mockReset();
    printing.mockResolvedValue(undefined);
    message.mockResolvedValue(DETAILS);
  });

  /** The reader, told what the shell bumps and told whether it can print. */
  function renderPrinting(askedToPrint = 0, language = "en") {
    const onPrintable = vi.fn();
    const view = (asked: number) => (
      <I18nProvider initial={language}>
        <MessageReader
          messageId="42"
          folderId="1"
          askedToPrint={asked}
          onPrintable={onPrintable}
        />
      </I18nProvider>
    );
    const { rerender, unmount } = render(view(askedToPrint));
    return {
      onPrintable,
      unmount,
      ask: (asked: number) => rerender(view(asked)),
    };
  }

  it("offers printing as an icon that still answers to a name", async () => {
    renderPrinting();
    await screen.findByText("Quarterly report");

    const button = screen.getByRole("button", { name: "Print" });

    expect(button.textContent).toBe("");
    expect(button.querySelector("svg")).toBeTruthy();
  });

  it("prints the body the frame draws, by its name, under the lines the pane shows", async () => {
    // The name the frame fetches the body by, and nothing of the body itself: a message never
    // crosses into this window.
    renderPrinting();
    await screen.findByText("Quarterly report");
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Print" })).toHaveProperty(
        "disabled",
        false,
      ),
    );

    fireEvent.click(screen.getByRole("button", { name: "Print" }));

    expect(printing).toHaveBeenCalledTimes(1);
    const [body, heading] = printing.mock.calls[0];
    expect(body).toBe("deadbeef");
    expect(heading.title).toBe("Quarterly report");
    expect(heading.rows.map((line) => line.label)).toEqual([
      "From",
      "To",
      "Copy to",
      "Received",
    ]);
    expect(heading.rightToLeft).toBe(false);
    expect(heading.language).toBe("en");
  });

  it("offers nothing to print until the body is drawn, nor while there is none to draw", async () => {
    let drawn: (body: Awaited<ReturnType<typeof openMessageBody>>) => void =
      () => {};
    bodyOf.mockReturnValueOnce(
      new Promise((resolve) => {
        drawn = resolve;
      }),
    );
    const { onPrintable } = renderPrinting();
    await screen.findByText("Quarterly report");

    expect(screen.getByRole("button", { name: "Print" })).toHaveProperty(
      "disabled",
      true,
    );
    expect(onPrintable).not.toHaveBeenCalledWith(true);

    await act(async () =>
      drawn({
        name: "nothing-here",
        url: "lyomsg://localhost/nothing-here",
        kind: "nothing",
        remoteBlocked: 0,
        remoteInvisible: 0,
        remoteNotShown: 0,
        remoteNotHad: 0,
        truncated: false,
        attachments: [],
      }),
    );

    expect(screen.getByRole("button", { name: "Print" })).toHaveProperty(
      "disabled",
      true,
    );
    expect(onPrintable).not.toHaveBeenCalledWith(true);
  });

  it("tells the shell it can print once the body is drawn, and that it cannot once it has gone", async () => {
    const { onPrintable, unmount } = renderPrinting();

    await waitFor(() => expect(onPrintable).toHaveBeenLastCalledWith(true));
    unmount();

    expect(onPrintable).toHaveBeenLastCalledWith(false);
  });

  it("prints when the shell asks, and not for what it asked before this was drawn", async () => {
    const { ask, onPrintable } = renderPrinting(3);
    await waitFor(() => expect(onPrintable).toHaveBeenLastCalledWith(true));

    expect(printing).not.toHaveBeenCalled();

    ask(4);

    await waitFor(() => expect(printing).toHaveBeenCalledTimes(1));
    expect(printing.mock.calls[0][0]).toBe("deadbeef");
  });

  it("asks once however fast Print is pressed twice", async () => {
    let answered: () => void = () => {};
    printing.mockReturnValueOnce(
      new Promise((resolve) => {
        answered = () => resolve(undefined);
      }),
    );
    renderPrinting();
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Print" })).toHaveProperty(
        "disabled",
        false,
      ),
    );

    fireEvent.click(screen.getByRole("button", { name: "Print" }));
    fireEvent.click(screen.getByRole("button", { name: "Print" }));

    expect(printing).toHaveBeenCalledTimes(1);
    await act(async () => answered());
    expect(screen.getByRole("button", { name: "Print" })).toHaveProperty(
      "disabled",
      false,
    );
  });

  it("says so in the window's own words when the dialog could not be brought", async () => {
    printing.mockRejectedValue({
      code: "internal",
      message: "The window a page is printed from could not be made.",
      path: null,
    });
    renderPrinting();
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Print" })).toHaveProperty(
        "disabled",
        false,
      ),
    );

    fireEvent.click(screen.getByRole("button", { name: "Print" }));

    // The product's name held together by a space that does not break, as the catalog writes it.
    expect((await screen.findByRole("alert")).textContent).toBe(
      "Lyonoyl\u00a0Mail could not print this message. Try again in a moment",
    );
    expect(screen.queryByText(/could not be made/)).toBeNull();
  });

  it("forgets that printing failed when another message is opened", async () => {
    printing.mockRejectedValue({ code: "internal", message: "", path: null });
    const { rerender } = render(
      <I18nProvider initial="en">
        <MessageReader messageId="42" folderId="1" />
      </I18nProvider>,
    );
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Print" })).toHaveProperty(
        "disabled",
        false,
      ),
    );
    fireEvent.click(screen.getByRole("button", { name: "Print" }));
    await screen.findByText(
      "Lyonoyl Mail could not print this message. Try again in a moment",
    );

    message.mockResolvedValue({ ...DETAILS, messageId: "43", subject: "Another one" });
    rerender(
      <I18nProvider initial="en">
        <MessageReader messageId="43" folderId="1" />
      </I18nProvider>,
    );

    await screen.findByText("Another one");
    expect(
      screen.queryByText(
        "Lyonoyl Mail could not print this message. Try again in a moment",
      ),
    ).toBeNull();
  });
});
