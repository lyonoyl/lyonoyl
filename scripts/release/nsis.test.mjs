import { describe, expect, it } from "vitest";

import { unpackedInstaller, unpackedLzma } from "./nsis.mjs";

// What liblzma made of `wordy()`, as raw LZMA ended by the format's own mark, behind the five bytes
// NSIS writes before a stream: with the properties NSIS packs with, and with others.
const PACKED = Buffer.from(
  "XQAAgAAAG45CZlXCGYs2A6actOFsJxQ1GlBBsIJ1rjhaY53KkfaGyK4KVPntMxuhBded/yr2wDYuwLMO7bcxuL1tqoJ9uZsAFyhxz/SuTKnCaFUfmmgAiif2jCuJ6yRDfu5+yqZqagHkpMaJjWsZzWluZnEsy7mNQ69umsDiO8//g4aRO0edA/TWT/tBMgxwUN8A0OSzJFDX8+Vg1LT/7BJcUSAXjftkuEoUk+vO0hu+sUZRHD82GR0tiggb0jBFFkqi1MHLGl+ncpz+cDU5wk8b/b8K5kCkNHm57eJuc/dRiE+hQPJrILv9DGeyOOzDdMZXj54Ks8DnhJOullno/k0GEr3exx0AlD4KsUKxECnRvA0XpqYpuwC66WxSHbcb9XBxUmyZb2c4SoMpRxrZwNdGVXYfgStQ/ZGKbyCE51SHO+E3IfX6+al5y9asm0b4AEGDST1zt12xRjgMjO4YVnlZendjFfhdgog/CgX34F5oxax5wzLyCVjXdczVY/D9Vr+TQQ1pBaMFZ540thDZkaDW1MNwrvtxRmKfKMKfgRX16yNfbTHH9vQK1MplKgy94GEUv72jVH+XfeBSb3oIjkTZtvHF14mI70iLLBa76GfxEcB/cT9EyzMiQAqRxVuawPYgqnLJTK//aBWOYzst70lLX8X+B1cbGv7ZFsKw/rfM3RwXV+hwOGFGF2TgsCs8/vesTayKy9M4BvW/LutAc9MX/YUK1mXDl4C2qQ//mk3DrhFcrfvJa67rtF8y+mw1K6HNX/wIhkYWnxhfFB9te+L/izelBQ==",
  "base64",
);
const PACKED_OTHERWISE = Buffer.from(
  "QAAAgAAAG45CVMsQPDAlcNDfrnTOSTCMhm7HIiQFD69yMajJUrc4SrNU4RnJxZT1MOHPW1+1i/lpivYynjdPtfLbKk7xW+jD6GJoAxzLnNJ0yDj1iseAQwBz44MbLVDM93in56exzoJ11Jn/XJhqLXc1rIrbjUPLguubMHHCFbpycigSahkhz6oWyW5ZzMLH/NvRTnFKPRnD/fK4r33feuRzaZOjIG+ksaI5kptjZ0vnraoMnuUGUiMCWvSz1EV4eFEJ6Y0VE3c0RkdARpmbgXg3gMRsUYK1ud/aQtIKL0WGkYmydaDaOUIZU1MSrLaZ+7MTlATWQG9T+04WRzm1wCYPuk+3RcOKhfjrNAe5bM7CCimTo70OWSy3hUxiTr9wKaX9vU0MjWA0hVbNjkvTrF7HwbGvgjtONagEo4riKQrnObkjsYRCtu8CBmQskKmbRWs0/VkQeHORdqFVjznR6znps9l89h194Mo/PmGUVGiGsUyKSpuLGGeMxz+gAhp6Eqq66bSSbTh06w2ug2bR4eUzqVugzlsc/KtLwPKZbnKHudDnXzkkK/56jnG+9JQ2+mhmQZsyx9hn8O6zLgOdQylwqXM2kK3xaGVXZ5YffyPg5lFHgFz2s36NzWWqdW0hFT4E3HAZLRx+rsGf4SJrAFXYfX7ce0ajWUq/2BQfTKcjtzJCNQ83kDd51Afsp6sES0as9/fOCj0S3gQ3LWGVqzMDl5GVLFrewJzWrZFzNnTgGB/qlAm0zWDctinXiEiKGpGxETU/TFIACsBgefHdCMT7+wyvssGwaVxF7FwNwcokR//087ID",
  "base64",
);

/**
 * A text whose words come back near and far, whole and in part, with a run in it longer than the room
 * the reader first makes, and which ends by repeating itself from four distances in turn, each time
 * the one used longest before, so that unpacking it takes every kind of step the format has.
 */
function wordy() {
  const rows = Array.from({ length: 48 }, (_, index) => index + 1)
    .map((row) => `${(row * row * 7919) % 10007} zeta ${"kappa ".repeat(row % 4)}${(row * 104729) % 9973} sigma${".".repeat(row % 23)}\n`)
    .join("");
  let text = `${rows}${"zeta kappa sigma ".repeat(20)}${"\0".repeat(70_000)}${rows.slice(0, 900)}`;
  for (let turn = 0; turn < 24; turn += 1) {
    const from = text.length - [101, 229, 373, 587][turn % 4];
    text += `${text.slice(from, from + 6 + (turn % 5))}${turn % 10}`;
  }
  return text;
}

/** An installer as NSIS lays one out: the program that unpacks it, the flags, the mark, the two lengths, what is packed, and the checksum. */
function installer(packed) {
  const head = Buffer.alloc(28);
  head.write("efbeadde4e756c6c736f6674496e7374", 4, "hex");
  head.writeUInt32LE(4096, 20);
  head.writeUInt32LE(head.length + packed.length + 4, 24);
  return Buffer.concat([Buffer.alloc(1024, "a program "), head, packed, Buffer.from("0000")]);
}

describe("an LZMA stream", () => {
  it("unpacks to what liblzma packed, byte for byte", () => {
    expect(unpackedLzma(PACKED).toString("latin1") === wordy()).toBe(true);
  });

  it("unpacks by the properties it names, whichever they are", () => {
    expect(PACKED_OTHERWISE[0]).not.toBe(PACKED[0]);
    expect(unpackedLzma(PACKED_OTHERWISE).toString("latin1") === wordy()).toBe(true);
  });

  it("is refused where it stops before its mark, wherever that is", () => {
    for (const length of [10, 60, PACKED.length - 6]) expect(() => unpackedLzma(PACKED.subarray(0, length))).toThrow("stops before its end");
  });

  it("is refused where it is not one: too short, with properties no stream has, or with a first byte other than zero", () => {
    const changed = (at, value) => Buffer.from(PACKED).fill(value, at, at + 1);

    for (const bytes of [Buffer.alloc(0), PACKED.subarray(0, 9), changed(0, 225), changed(5, 1)]) expect(() => unpackedLzma(bytes)).toThrow("it is not an LZMA stream");
  });

  it("is refused where it copies from before its own start", () => {
    expect(() => unpackedLzma(Buffer.concat([PACKED.subarray(0, 6), Buffer.alloc(40, 0xff)]))).toThrow("copies from before its start");
  });
});

describe("a Windows installer", () => {
  it("unpacks to what it installs, without the program in front and the checksum behind", () => {
    expect(unpackedInstaller(installer(PACKED)).toString("latin1") === wordy()).toBe(true);
  });

  it("is refused where NSIS did not make it", () => {
    expect(() => unpackedInstaller(Buffer.alloc(4096, "a program "))).toThrow("it is not an installer NSIS made");
  });

  it("is refused where it is cut short, by one byte of its checksum or before its lengths", () => {
    const whole = installer(PACKED);

    expect(() => unpackedInstaller(whole.subarray(0, whole.length - 1))).toThrow("it is cut short");
    expect(() => unpackedInstaller(whole.subarray(0, 1024 + 24))).toThrow("it is not an installer NSIS made");
  });

  it("is refused where its files are packed one by one, each behind its length, rather than whole", () => {
    expect(() => unpackedInstaller(installer(Buffer.concat([Buffer.from([0x10, 0x20, 0, 0x80]), PACKED])))).toThrow("LZMA stream");
  });
});
