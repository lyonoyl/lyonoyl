import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

import { describe, expect, it } from "vitest";

import { buttonVariants } from "@/shared/ui/primitives/button";

/**
 * The schemes the interface offers and the palettes the stylesheet defines have to be the same set.
 *
 * They are written in two places because they are two different things — a name to choose and a
 * set of colours to wear — and nothing but this holds them together. A scheme offered with no
 * palette leaves the window wearing the one before it, which reads as the click having done
 * nothing; a palette nobody can choose is dead weight nobody notices.
 */

const root = join(__dirname, "..", "..");
const CSS = readFileSync(join(root, "src", "index.css"), "utf8");
/** The choice of colours, which the settings screen and the onboarding both offer. */
const CHOICE = readFileSync(join(root, "src", "shared", "ui", "Colours.tsx"), "utf8");
const generated = (name: string) =>
  readFileSync(join(root, "src", "shared", "ipc", "generated", name), "utf8");

/** The schemes the core will accept, which is the list everything else is measured against. */
const namesIn = (dto: string) =>
  [...dto.matchAll(/"([A-Za-z]+)"/g)].map((found) => found[1]);

/**
 * Each side: the schemes the core accepts, the one that needs no attribute because it is the block
 * every palette of that side restates, and how a chosen one is named in the stylesheet.
 */
const SIDES = [
  {
    side: "dark",
    known: namesIn(generated("DarkSchemeDto.ts")),
    offered: 6,
    plain: "graphite",
    plainBlock: /^\.dark \{/m,
    selector: (scheme: string) => `.dark[data-scheme="${scheme}"] {`,
  },
  {
    side: "light",
    known: namesIn(generated("LightSchemeDto.ts")),
    offered: 5,
    plain: "paper",
    plainBlock: /^:root \{/m,
    selector: (scheme: string) =>
      `:root:not(.dark)[data-light-scheme="${scheme}"] {`,
  },
] as const;

/** The body of the first block that opens with `opening`. */
const blockAfter = (opening: string | RegExp) =>
  (typeof opening === "string"
    ? CSS.split(opening)[1]
    : CSS.split(opening)[1]
  )?.split("}")[0] ?? "";

/** The colours a block sets, by name. A size in the same block — the corners' radius — is not one. */
const tokens = (block: string) =>
  new Set(
    [...block.matchAll(/--([a-z-]+):\s*(?:#|oklch\()/g)].map((f) => f[1]),
  );

describe.each(SIDES)("the $side palettes", (side) => {
  it("are a set worth offering at all", () => {
    expect(side.known.length).toBe(side.offered);
    expect(side.known).toContain(side.plain);
  });

  it("each have colours in the stylesheet", () => {
    for (const scheme of side.known) {
      // The plain one is the side's own block — the palette this application has always worn, and
      // the one a person who never opened settings is wearing right now.
      const defined =
        scheme === side.plain
          ? side.plainBlock.test(CSS)
          : CSS.includes(side.selector(scheme));

      expect(defined, `${scheme} has no colours`).toBe(true);
    }
  });

  it("each state the whole palette rather than leaning on the one above", () => {
    // A token left out quietly takes the plain palette's value, and a colour belonging to no scheme
    // is the kind of thing nobody notices until a screenshot.
    const plain = tokens(blockAfter(side.plainBlock));
    expect(plain.size).toBeGreaterThan(20);

    for (const scheme of side.known.filter((name) => name !== side.plain)) {
      const block = tokens(blockAfter(side.selector(scheme)));
      const missing = [...plain].filter((token) => !block.has(token));

      expect(
        missing,
        `${scheme} leaves these to another scheme: ${missing.join(", ")}`,
      ).toEqual([]);
    }
  });

  it("are every one of them offered where the colours are chosen", () => {
    for (const scheme of side.known) {
      expect(CHOICE.includes(`"${scheme}"`), `${scheme} is not offered`).toBe(
        true,
      );
    }
  });
});

/**
 * How light a colour is, as WCAG measures it, from the two ways the stylesheet writes one: a hex
 * value, and the `oklch()` the plain palettes are written in.
 */
function luminance(colour: string): number {
  const linear = (channel: number) =>
    channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
  const clamp = (value: number) => Math.min(1, Math.max(0, value));
  const weigh = ([r, g, b]: [number, number, number]) =>
    0.2126 * clamp(r) + 0.7152 * clamp(g) + 0.0722 * clamp(b);

  const hex = /^#([0-9a-f]{6})$/i.exec(colour);
  if (hex) {
    const [r, g, b] = [0, 2, 4].map(
      (at) => parseInt(hex[1].slice(at, at + 2), 16) / 255,
    );
    return weigh([linear(r), linear(g), linear(b)]);
  }

  const oklch = /^oklch\(([\d.]+) ([\d.]+) ([\d.]+)\)$/.exec(colour);
  if (!oklch) throw new Error(`not a colour this test reads: ${colour}`);
  const [lightness, chroma, hue] = oklch.slice(1).map(Number);
  const a = chroma * Math.cos((hue * Math.PI) / 180);
  const b = chroma * Math.sin((hue * Math.PI) / 180);
  const l = (lightness + 0.3963377774 * a + 0.2158037573 * b) ** 3;
  const m = (lightness - 0.1055613458 * a - 0.0638541728 * b) ** 3;
  const s = (lightness - 0.0894841775 * a - 1.291485548 * b) ** 3;

  return weigh([
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ]);
}

/** WCAG's contrast between two colours, from 1 to 21. */
function contrast(one: string, other: string): number {
  const [lighter, darker] = [luminance(one), luminance(other)].sort(
    (x, y) => y - x,
  );
  return (lighter + 0.05) / (darker + 0.05);
}

/** Every palette the stylesheet defines, by a name to report it under, as token → colour. */
function palettes(): Array<[string, Map<string, string>]> {
  const read = (block: string) =>
    new Map(
      [...block.matchAll(/--([a-z-]+):\s*([^;]+);/g)].map((f) => [
        f[1],
        f[2].trim(),
      ]),
    );
  const found: Array<[string, Map<string, string>]> = [
    ["paper", read(blockAfter(/^:root \{/m))],
    ["graphite", read(blockAfter(/^\.dark \{/m))],
  ];
  for (const side of SIDES) {
    for (const scheme of side.known.filter((name) => name !== side.plain)) {
      found.push([scheme, read(blockAfter(side.selector(scheme)))]);
    }
  }
  return found;
}

/** AA for text of an ordinary size. */
const READABLE = 4.5;
/** AA for what is drawn and is not text. */
const SEEN = 3;

describe("the palettes keep text readable", () => {
  // The pairs text is read on everywhere: the page, cards and menus, a row lit by the pointer or
  // the selection, the column of mailboxes, and the quieter text beside it all.
  const READ_ON = [
    ["foreground", "background"],
    ["card-foreground", "card"],
    ["popover-foreground", "popover"],
    ["secondary-foreground", "secondary"],
    ["accent-foreground", "accent"],
    ["muted-foreground", "background"],
    ["sidebar-foreground", "sidebar"],
    ["sidebar-accent-foreground", "sidebar-accent"],
  ] as const;

  it.each(palettes())("%s", (_name, palette) => {
    for (const [text, ground] of READ_ON) {
      const measured = contrast(palette.get(text)!, palette.get(ground)!);
      expect(
        measured,
        `${text} on ${ground} is ${measured.toFixed(2)}`,
      ).toBeGreaterThanOrEqual(READABLE);
    }
  });

  // And the rest: text on a button, quieter text on a lit row, and red wherever it is drawn — the
  // page, a card, a menu, the column of mailboxes, a lit row, a menu's lit item, and a button that
  // does damage at rest and pointed at. Every palette, its project's or this application's own.
  const AND_ON = [
    ["primary-foreground", "primary"],
    ["sidebar-primary-foreground", "sidebar-primary"],
    ["muted-foreground", "muted"],
    ["muted-foreground", "accent"],
    ["muted-foreground", "sidebar-accent"],
    ["muted-foreground", "secondary"],
    ["destructive", "background"],
    ["destructive", "card"],
    ["destructive", "popover"],
    ["destructive", "sidebar"],
    ["destructive", "secondary"],
    ["destructive", "muted"],
    ["destructive", "accent"],
    ["destructive", "sidebar-accent"],
  ] as const;

  it.each(palettes())("%s, every pair", (_name, palette) => {
    for (const [text, ground] of AND_ON) {
      const measured = contrast(palette.get(text)!, palette.get(ground)!);
      expect(
        measured,
        `${text} on ${ground} is ${measured.toFixed(2)}`,
      ).toBeGreaterThanOrEqual(READABLE);
    }
    // A button that does damage, pointed at: the stylesheet lights it as the secondary one is lit.
    const lit = mixed(palette.get("secondary")!, palette.get("foreground")!, 0.05);
    const measured = contrast(palette.get("destructive")!, lit);
    expect(
      measured,
      `destructive on a lit button is ${measured.toFixed(2)}`,
    ).toBeGreaterThanOrEqual(READABLE);
  });

  // The dot of unread mail and the flag: on the page, and on a chosen row.
  it.each(palettes())("%s, the marks on a row of the list", (_name, palette) => {
    for (const mark of ["primary", "flag"]) {
      for (const ground of ["background", "muted"]) {
        const measured = contrast(palette.get(mark)!, palette.get(ground)!);
        expect(
          measured,
          `${mark} on ${ground} is ${measured.toFixed(2)}`,
        ).toBeGreaterThanOrEqual(SEEN);
      }
    }
  });

  it.each(palettes())("%s, a flag that is red and no shade of grey", (_name, palette) => {
    const [, chroma, hue] = oklchOf(palette.get("flag")!);
    expect(chroma, `its colour is ${chroma.toFixed(3)} strong`).toBeGreaterThan(0.1);
    expect(Math.min(hue, 360 - hue), `its hue is ${hue.toFixed(0)}`).toBeLessThan(40);
  });

  it("draws a button that does damage on the grounds measured above", () => {
    const classes = buttonVariants({ variant: "danger" }).split(" ");
    expect(classes).toEqual(
      expect.arrayContaining([
        "bg-secondary",
        "text-destructive",
        "hover:bg-[color-mix(in_oklch,var(--secondary),var(--foreground)_5%)]",
      ]),
    );
    expect(classes.filter((one) => one.includes("bg-destructive"))).toEqual([]);
  });

  it("draws no red words on a wash of their own red, where no red of any palette reads", () => {
    // shadcn's `destructive` button and menu item wash their own red under red words. What does
    // damage is drawn by the `danger` button and the item `DangerMenuItem` makes of the menu's,
    // and nothing else in the window washes red under its words.
    const washed = sources(join(root, "src")).filter((file) => {
      if (file.includes(join("shared", "ui", "primitives"))) return false;
      const code = readFileSync(file, "utf8");
      const asShipped =
        /variant(=|: )"destructive"/.test(code) &&
        !file.endsWith(join("shared", "ui", "DangerMenuItem.tsx"));
      return asShipped || /bg-destructive/.test(code);
    });
    expect(washed).toEqual([]);
  });
});

/** Every source file of the window under `directory`, its tests left out. */
function sources(directory: string): string[] {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const path = join(directory, entry.name);
    if (entry.isDirectory()) return sources(path);
    return /\.tsx?$/.test(entry.name) && !/\.test\.tsx?$/.test(entry.name) ? [path] : [];
  });
}

/** Two colours mixed as `color-mix(in oklch, …)` mixes them, written as `luminance` reads one. */
function mixed(one: string, other: string, share: number): string {
  const [l1, c1, h1] = oklchOf(one);
  const [l2, c2, h2] = oklchOf(other);
  // A grey has no hue, and the mix takes the other colour's.
  const from = c1 < 1e-4 ? h2 : h1;
  const to = c2 < 1e-4 ? h1 : h2;
  const turn = ((((to - from) % 360) + 540) % 360) - 180;
  const hue = (from + turn * share + 360) % 360;
  return `oklch(${l1 + (l2 - l1) * share} ${c1 + (c2 - c1) * share} ${hue})`;
}

/** A colour as `oklch()` numbers, from either way the stylesheet writes one. */
function oklchOf(colour: string): [number, number, number] {
  const written = /^oklch\(([\d.]+) ([\d.]+) ([\d.]+)\)$/.exec(colour);
  if (written) return [Number(written[1]), Number(written[2]), Number(written[3])];
  const hex = /^#([0-9a-f]{6})$/i.exec(colour);
  if (!hex) throw new Error(`not a colour this test reads: ${colour}`);
  const [r, g, b] = [0, 2, 4].map((at) => {
    const channel = parseInt(hex[1].slice(at, at + 2), 16) / 255;
    return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
  });
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const a = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const bb = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    Math.hypot(a, bb),
    ((Math.atan2(bb, a) * 180) / Math.PI + 360) % 360,
  ];
}
