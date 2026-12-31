import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { I18nProvider } from "@/shared/i18n";

import { NotAttached, type Refused } from "./NotAttached";

afterEach(cleanup);

/** Each line said, in order. */
function said(refused: Refused[], language = "en"): string[] {
  render(
    <I18nProvider initial={language}>
      <NotAttached refused={refused} />
    </I18nProvider>,
  );
  return Array.from(
    screen.queryByRole("alert")?.querySelectorAll("p") ?? [],
    (line) => line.textContent ?? "",
  );
}

const photographs = (count: number): Refused[] =>
  Array.from({ length: count }, (_, at) => ({
    name: `IMG_${at + 1}.jpg`,
    why: "tooLarge",
  }));

describe("NotAttached", () => {
  it("names one thing in the sentence that says why it did not go", () => {
    expect(
      said([
        { name: "Holiday", why: "folder" },
        { name: "notes.txt", why: "notRead" },
        { name: "video.mov", why: "tooLarge" },
        { name: "report alias", why: "alias" },
      ]),
    ).toEqual([
      "The folder “Holiday” is not attached because only files can be attached. To send it, compress it into one file first",
      "The file “notes.txt” is not attached because it could not be read",
      "The file “video.mov” is not attached because the message would be too large",
      "The file “report alias” is not attached because it only points to the original. Attach the original instead",
    ]);
  });

  it("says a reason once for all it holds for, with their names under it", () => {
    // Dropped in one heap, in no order: what one reason holds for is gathered from all over it.
    expect(
      said([
        { name: "notes.txt", why: "notRead" },
        { name: "report alias", why: "alias" },
        { name: "Holiday", why: "folder" },
        { name: "plan.txt", why: "notRead" },
        { name: "budget alias", why: "alias" },
        { name: "Photos", why: "folder" },
      ]),
    ).toEqual([
      "2 files are not attached because they could not be read",
      "“notes.txt” and “plan.txt”",
      "2 files are not attached because they only point to the originals. Attach the originals instead",
      "“report alias” and “budget alias”",
      "2 folders are not attached because only files can be attached. To send them, compress them into one file first",
      "“Holiday” and “Photos”",
    ]);
  });

  it("shows six names whole, and counts what is past the fifth of seven", () => {
    expect(said(photographs(6))).toEqual([
      "6 files are not attached because even one of them would make the message too large",
      "“IMG_1.jpg”, “IMG_2.jpg”, “IMG_3.jpg”, “IMG_4.jpg”, “IMG_5.jpg”, and “IMG_6.jpg”",
    ]);
    cleanup();

    expect(said(photographs(7))).toEqual([
      "7 files are not attached because even one of them would make the message too large",
      "“IMG_1.jpg”, “IMG_2.jpg”, “IMG_3.jpg”, “IMG_4.jpg”, “IMG_5.jpg”, and 2 more",
    ]);
  });

  it("keeps the word that joins a list in Thai off the quotation marks beside it", () => {
    // Its list of plain words closes the word up to what follows, as the counted rest is written.
    const names = (count: number) => {
      const under = said(photographs(count), "th")[1];
      cleanup();
      return under;
    };

    expect(names(2)).toBe("“IMG_1.jpg” และ “IMG_2.jpg”");
    expect(names(3)).toBe("“IMG_1.jpg” “IMG_2.jpg” และ “IMG_3.jpg”");
    expect(names(7)).toBe(
      "“IMG_1.jpg” “IMG_2.jpg” “IMG_3.jpg” “IMG_4.jpg” “IMG_5.jpg” และอีก 2 รายการ",
    );
  });

  it("says nothing when everything went", () => {
    said([]);

    expect(screen.queryByRole("alert")).toBeNull();
  });
});
