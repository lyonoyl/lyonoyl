import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { I18nProvider } from "@/shared/i18n";
import type { SentHereDto } from "@/shared/ipc/generated/SentHereDto";

import { SentHereReader } from "./SentHereReader";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return {
    ...actual,
    askAboutAWrittenLink: vi.fn(),
    openLink: vi.fn(),
    writeFromLink: vi.fn(),
  };
});

const client = await import("@/shared/ipc/client");
const asking = vi.mocked(client.askAboutAWrittenLink);
const opening = vi.mocked(client.openLink);
const writingFrom = vi.mocked(client.writeFromLink);

beforeEach(() => {
  writingFrom.mockReset();
  asking.mockReset();
  opening.mockReset();
  opening.mockResolvedValue(undefined);
});

const SENT: SentHereDto = {
  id: 4,
  sentAs: "<4@example.com>",
  sender: "zeta@example.com",
  senderName: null,
  to: ["kappa@example.net", "sigma@example.org"],
  cc: ["records@example.com"],
  bcc: ["archive@example.com"],
  subject: "About Tuesday",
  body: "Shall we meet\n\n  at noon?",
  preview: "Shall we meet at noon?",
  files: ["agenda.pdf", "notes.txt"],
  writtenAt: 1_700_000_000,
  onItsWay: true,
};

function show(sent: SentHereDto) {
  render(
    <I18nProvider initial="en">
      <SentHereReader sent={sent} accountId="acc-1" />
    </I18nProvider>,
  );
  return screen.getByRole("article");
}

/** What each label in the header says, in the order it is drawn. */
function header(article: HTMLElement): [string, string][] {
  return [...article.querySelectorAll("dt")].map((term) => [
    term.textContent ?? "",
    term.nextElementSibling?.textContent ?? "",
  ]);
}

describe("a message sent from here, in the reader", () => {
  it("shows who it is from and who it went to, what it says and what it carries", () => {
    const article = show(SENT);

    expect(
      within(article).getByRole("heading", { level: 1 }).textContent,
    ).toBe("About Tuesday");
    expect(header(article)).toEqual([
      ["From", "zeta@example.com"],
      ["To", "kappa@example.net and sigma@example.org"],
      ["Copy to", "records@example.com"],
      ["Blind copy to", "archive@example.com"],
    ]);
    // As written, line breaks and all.
    expect(
      within(article).getByText(
        (_, element) =>
          element?.tagName === "DIV" &&
          element.textContent === "Shall we meet\n\n  at noon?",
      ).className,
    ).toContain("whitespace-pre-wrap");
    expect(
      within(article)
        .getAllByRole("listitem")
        .map((file) => file.textContent),
    ).toEqual(["agenda.pdf", "notes.txt"]);
  });

  it("shows the name it went out with and then its address, as its copy's From line will", () => {
    const article = show({ ...SENT, senderName: "Zeta\u202E Quorin" });

    expect(header(article)[0]).toEqual([
      "From",
      "Zeta\u202E Quorin <zeta@example.com>",
    ]);
    // Each set apart, so a name that turns text around cannot turn the address with it.
    const [name, address, ...more] = Array.from(
      article.querySelector("dd")!.querySelectorAll("bdi"),
    );
    expect(more).toEqual([]);
    expect(name.textContent).toBe("Zeta\u202E Quorin");
    expect(address.textContent).toBe("<zeta@example.com>");
    expect(name.contains(address)).toBe(false);
  });

  it("leaves out a field nobody was put in, and the files when there are none", () => {
    const article = show({ ...SENT, cc: [], bcc: [], files: [] });

    expect(header(article)).toEqual([
      ["From", "zeta@example.com"],
      ["To", "kappa@example.net and sigma@example.org"],
    ]);
    expect(within(article).queryByText("Files")).toBeNull();
    expect(within(article).queryByRole("list")).toBeNull();
  });

  it("names a message with no subject as the list does", () => {
    const article = show({ ...SENT, subject: "   " });

    expect(
      within(article).getByRole("heading", { level: 1 }).textContent,
    ).toBe("(no subject)");
  });

  it("draws text that reads like markup as the text it is", () => {
    // What was quoted from a message being answered is part of what was written, and nothing in
    // it becomes part of the window.
    const article = show({
      ...SENT,
      body: "<b>bold</b><img src=x onerror=alert(1)>",
      subject: "<i>About</i>",
      files: ["<script>.txt"],
    });

    expect(article.querySelector("b, i, img, script")).toBeNull();
    expect(article.textContent).toContain(
      "<b>bold</b><img src=x onerror=alert(1)>",
    );
    expect(article.textContent).toContain("<i>About</i>");
  });

  it("keeps the direction each piece was written in", () => {
    const article = show(SENT);

    expect(
      within(article).getByRole("heading", { level: 1 }).getAttribute("dir"),
    ).toBe("auto");
    // Who it is from is set apart piece by piece, as its copy's From line is, and the rest each
    // run their own way.
    const [from, ...rest] = Array.from(article.querySelectorAll("dd"));
    expect(
      Array.from(from.querySelectorAll("bdi"), (piece) => piece.textContent),
    ).toEqual(["zeta@example.com"]);
    for (const description of rest) {
      expect(description.getAttribute("dir")).toBe("auto");
    }
    for (const file of within(article).getAllByRole("listitem")) {
      expect(file.getAttribute("dir")).toBe("auto");
    }
  });

  it("offers nothing to act on", () => {
    // Answering, filing and throwing away are done to the server's copy, which takes this one's
    // place in seconds; a button here would act on a message no server holds yet.
    const article = show(SENT);

    expect(within(article).queryByRole("button")).toBeNull();
  });

  it("offers the addresses it was written with as links, and leaves the rest as it was written", () => {
    const article = show({
      ...SENT,
      body: "The agenda is at https://example.com/agenda.\nOr www.example.org, as before.",
    });

    const links = within(article).getAllByRole("button");
    expect(links.map((link) => link.textContent)).toEqual([
      "https://example.com/agenda",
      "www.example.org",
    ]);
    // Every character of what was written is still there, in its place.
    expect(article.textContent).toContain(
      "The agenda is at https://example.com/agenda.\nOr www.example.org, as before.",
    );
  });

  it("asks the core about the address pressed, and asks the person the question every link gets", async () => {
    asking.mockResolvedValue({
      name: "held-1",
      host: "example.com",
      hostAsWritten: null,
      url: "https://example.com/agenda",
      tagsRemoved: 0,
      says: null,
      alwaysAsked: false,
      mailto: false,
    });
    const article = show({ ...SENT, body: "See https://example.com/agenda now" });

    fireEvent.click(
      within(article).getByRole("button", { name: "https://example.com/agenda" }),
    );

    const question = await screen.findByRole("dialog", { name: "Open this link?" });
    expect(asking).toHaveBeenCalledWith("acc-1", 4, "https://example.com/agenda");
    expect(question.textContent).toContain("example.com");

    fireEvent.click(within(question).getByRole("button", { name: "Open" }));
    expect(opening).toHaveBeenCalledWith("held-1");
  });

  it("opens the address pressed at once where the question is turned off", async () => {
    asking.mockResolvedValue({
      name: "held-1",
      host: "example.com",
      hostAsWritten: null,
      url: "https://example.com/agenda",
      tagsRemoved: 0,
      says: null,
      alwaysAsked: false,
      mailto: false,
    });
    render(
      <I18nProvider initial="en">
        <SentHereReader
          sent={{ ...SENT, body: "See https://example.com/agenda now" }}
          accountId="acc-1"
          askBeforeLinks={false}
        />
      </I18nProvider>,
    );

    fireEvent.click(
      within(screen.getByRole("article")).getByRole("button", {
        name: "https://example.com/agenda",
      }),
    );

    await waitFor(() => expect(opening).toHaveBeenCalledWith("held-1"));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("opens a new message for an address pressed, written from the account it was sent from", async () => {
    asking.mockResolvedValue({
      name: "held-2",
      host: "",
      hostAsWritten: null,
      url: "mailto:kappa@example.net",
      tagsRemoved: 0,
      says: null,
      alwaysAsked: false,
      mailto: true,
    });
    writingFrom.mockResolvedValue({
      to: ["kappa@example.net"],
      cc: [],
      bcc: [],
      subject: "",
      body: "",
    });
    const onWrite = vi.fn();
    render(
      <I18nProvider initial="en">
        <SentHereReader
          sent={{ ...SENT, body: "Write to kappa@example.net" }}
          accountId="acc-1"
          onWrite={onWrite}
        />
      </I18nProvider>,
    );

    fireEvent.click(
      within(screen.getByRole("article")).getByRole("button", {
        name: "kappa@example.net",
      }),
    );

    await waitFor(() =>
      expect(onWrite).toHaveBeenCalledWith({
        to: "kappa@example.net",
        cc: "",
        bcc: "",
        subject: "",
        body: "",
        answering: null,
        chain: [],
        fromAccount: "acc-1",
      }),
    );
    expect(writingFrom).toHaveBeenCalledWith("held-2");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("asks about a page's address even where mail links open a message", async () => {
    asking.mockResolvedValue({
      name: "held-1",
      host: "example.com",
      hostAsWritten: null,
      url: "https://example.com/agenda",
      tagsRemoved: 0,
      says: null,
      alwaysAsked: false,
      mailto: false,
    });
    const onWrite = vi.fn();
    render(
      <I18nProvider initial="en">
        <SentHereReader
          sent={{ ...SENT, body: "See https://example.com/agenda now" }}
          accountId="acc-1"
          onWrite={onWrite}
        />
      </I18nProvider>,
    );

    fireEvent.click(
      within(screen.getByRole("article")).getByRole("button", {
        name: "https://example.com/agenda",
      }),
    );

    expect(
      await screen.findByRole("dialog", { name: "Open this link?" }),
    ).toBeTruthy();
    expect(writingFrom).not.toHaveBeenCalled();
    expect(onWrite).not.toHaveBeenCalled();
  });

  it("asks about an address pressed where nobody takes the new message", async () => {
    asking.mockResolvedValue({
      name: "held-2",
      host: "",
      hostAsWritten: null,
      url: "mailto:kappa@example.net",
      tagsRemoved: 0,
      says: null,
      alwaysAsked: false,
      mailto: true,
    });
    const article = show({ ...SENT, body: "Write to kappa@example.net" });

    fireEvent.click(
      within(article).getByRole("button", { name: "kappa@example.net" }),
    );

    expect(
      await screen.findByRole("dialog", { name: "Open this link?" }),
    ).toBeTruthy();
    expect(writingFrom).not.toHaveBeenCalled();
  });

  it("asks nothing when the core does not find the address in the message", async () => {
    // Read back since it was drawn, or not an address it holds: nothing to ask about, nothing opened.
    asking.mockRejectedValue({ code: "invalidRequest", message: "", path: null });
    const article = show({ ...SENT, body: "See https://example.com/agenda now" });

    fireEvent.click(within(article).getByRole("button"));
    await act(async () => {});

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(opening).not.toHaveBeenCalled();
  });
});
