import { describe, expect, it } from "vitest";

import { createTranslator } from "@/shared/i18n";
import type { MessageDetailsDto } from "@/shared/ipc/generated/MessageDetailsDto";

import { printedHeading } from "./printed";

const MESSAGE: MessageDetailsDto = {
  messageId: "42",
  subject: "Quarterly report",
  sender: "Zeta Quorin",
  senderAddress: "zeta@example.com",
  to: { shown: ["kappa@example.net"], all: 1 },
  cc: { shown: ["sigma@example.org"], all: 1 },
  receivedAt: 1_700_000_000,
  unread: false,
  bodyState: "headersOnly",
  accountId: "acc-1",
  addressedToMore: true,
  named: null,
  chain: [],
  placements: [{ folderId: "1", folderName: "INBOX", folderRole: "inbox" }],
  flaggedIn: [],
  archive: null,
  junk: [],
};

/** Set apart as the reader sets a name or an address apart. */
const apart = (text: string) => `\u2068${text}\u2069`;

function heading(message: MessageDetailsDto, language = "en") {
  const dates = new Intl.DateTimeFormat(language, {
    dateStyle: "full",
    timeStyle: "short",
  });

  return {
    printed: printedHeading(message, {
      t: createTranslator(language as "en"),
      language,
      dir: language === "ar" ? "rtl" : "ltr",
      dates,
    }),
    when: dates.format(new Date(message.receivedAt * 1000)),
  };
}

describe("printedHeading", () => {
  it("prints the subject over who it is from, who it is for, who is kept informed and when", () => {
    const { printed, when } = heading(MESSAGE);

    expect(printed).toEqual({
      title: "Quarterly report",
      rows: [
        {
          label: "From",
          value: `${apart("Zeta Quorin")} <${apart("zeta@example.com")}>`,
        },
        { label: "To", value: apart("kappa@example.net") },
        { label: "Copy to", value: apart("sigma@example.org") },
        { label: "Received", value: when },
      ],
      rightToLeft: false,
      language: "en",
    });
  });

  it("sets a name apart from the address beside it, whatever characters the name carries", () => {
    // A name ending in a character that turns text around would otherwise turn the address round
    // on paper, and the line would name somebody else.
    const { printed } = heading({ ...MESSAGE, sender: "Zeta \u202emoc.elpmaxe" });

    expect(printed.rows[0].value).toBe(
      `\u2068Zeta \u202emoc.elpmaxe\u2069 <${apart("zeta@example.com")}>`,
    );
  });

  it("writes whichever of the name and the address a message gave, and no line for neither", () => {
    expect(heading({ ...MESSAGE, sender: null }).printed.rows[0]).toEqual({
      label: "From",
      value: apart("zeta@example.com"),
    });
    expect(
      heading({ ...MESSAGE, senderAddress: null }).printed.rows[0],
    ).toEqual({ label: "From", value: apart("Zeta Quorin") });
    expect(
      heading({ ...MESSAGE, sender: null, senderAddress: null }).printed.rows.map(
        (row) => row.label,
      ),
    ).toEqual(["To", "Copy to", "Received"]);
  });

  it("writes every address handed over, and how many more there are", () => {
    const { printed } = heading({
      ...MESSAGE,
      to: { shown: ["kappa@example.net", "sigma@example.org"], all: 5 },
    });

    expect(printed.rows[1]).toEqual({
      label: "To",
      value: `${apart("kappa@example.net")}, ${apart("sigma@example.org")}, and 3 more`,
    });
  });

  it("writes no line for a header that names nobody", () => {
    const { printed } = heading({
      ...MESSAGE,
      to: { shown: [], all: 0 },
      cc: { shown: [], all: 0 },
    });

    expect(printed.rows.map((row) => row.label)).toEqual(["From", "Received"]);
  });

  it("calls a message without a subject what the list calls it", () => {
    expect(heading({ ...MESSAGE, subject: null }).printed.title).toBe(
      "(no subject)",
    );
  });

  it("is written in the window's language, running the way it runs", () => {
    const { printed } = heading(MESSAGE, "ar");

    expect(printed.language).toBe("ar");
    expect(printed.rightToLeft).toBe(true);
    expect(printed.rows.map((row) => row.label)).toEqual([
      "من",
      "إلى",
      "نسخة إلى",
      "تاريخ الاستلام",
    ]);
  });
});
