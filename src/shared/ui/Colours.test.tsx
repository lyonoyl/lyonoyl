import { readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { LANGUAGES, SOURCE_LANGUAGE } from "@/shared/i18n/catalog";

const catalog = new Set(Object.keys(LANGUAGES[SOURCE_LANGUAGE].catalog));

/** The catalogue keys a text names, each in its quotes. */
const keysIn = (text: string) =>
  [...text.matchAll(/"([a-z]+\.[A-Za-z0-9]+)"/g)]
    .map((found) => found[1])
    .filter((key) => catalog.has(key));

describe("Colours", () => {
  it("names no words of its own: each screen that offers it hands it the words it shows", () => {
    // Words named here would be one screen's words shown on another, and a change to them in one
    // place would change both.
    expect(keysIn('t("onboarding.theme") and t("settings.theme")')).toEqual([
      "onboarding.theme",
      "settings.theme",
    ]);
    for (const file of ["Colours.tsx", "Choice.tsx", "Palettes.tsx"]) {
      expect(keysIn(readFileSync(join(__dirname, file), "utf8")), file).toEqual([]);
    }
  });
});
