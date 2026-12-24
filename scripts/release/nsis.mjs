// What a Windows installer unpacks, read from the installer without running it.
//
// Tauri has NSIS pack an installer whole: its script, with every text the script uses, and then each
// file it installs, one after another in a single LZMA stream, behind the program that unpacks them.
// Node reads no LZMA, so it is unpacked here, by the format's own specification.
// `scripts/release/installers.mjs` reads what comes of it for anything naming the machine that made
// the installer.

/** What marks where an installer's data begins: a number and a name NSIS writes there, after four bytes of flags. */
const MARK = Buffer.from("efbeadde4e756c6c736f6674496e7374", "hex");

/** Past the mark: the script's length unpacked, then the length of all from the flags to the end of the file, and then the data, with a checksum behind it that nothing here reads. */
const LENGTH = 20;
const DATA = 24;

/** An even chance, in the 2048ths LZMA counts a chance in. */
const EVEN = 1024;

/** What a distance reads as where the stream says it has ended. */
const ENDED = 0xffffffff;

const chances = (count) => new Uint16Array(count).fill(EVEN);

/** The chances a match's length is read by: how long it is roughly, then exactly, by where it stands. */
const lengths = () => ({ which: chances(2), short: chances(16 << 3), middle: chances(16 << 3), long: chances(1 << 8) });

/**
 * What an LZMA stream unpacks to: a byte of properties, four of the dictionary's size, which nothing
 * here needs, since all it unpacks is kept, and the coded bytes, ended by the format's own mark. A
 * stream that is not one, or that stops before its mark, is refused.
 */
export function unpackedLzma(stream) {
  const properties = stream[0];
  if (stream.length < 10 || properties >= 9 * 5 * 5 || stream[5] !== 0) throw new Error("it is not an LZMA stream");
  const contextBits = properties % 9;
  const placeMask = (1 << (Math.floor(properties / 9) % 5)) - 1;
  const positionMask = (1 << Math.floor(properties / 45)) - 1;

  let at = 10;
  let range = 0xffffffff;
  let code = stream.readUInt32BE(6);

  const refill = () => {
    if (range >= 0x1000000) return;
    if (at >= stream.length) throw new Error("the LZMA stream stops before its end");
    range = (range << 8) >>> 0;
    code = ((code << 8) | stream[at]) >>> 0;
    at += 1;
  };
  const bit = (odds, index) => {
    const chance = odds[index];
    const bound = (range >>> 11) * chance;
    let read = 0;
    if (code < bound) {
      range = bound;
      odds[index] = chance + ((2048 - chance) >> 5);
    } else {
      range -= bound;
      code -= bound;
      odds[index] = chance - (chance >> 5);
      read = 1;
    }
    refill();
    return read;
  };
  /** A number of `count` bits, each as likely one as the other. */
  const plain = (count) => {
    let value = 0;
    for (let index = 0; index < count; index += 1) {
      range >>>= 1;
      const one = code >= range;
      if (one) code -= range;
      value = value * 2 + (one ? 1 : 0);
      refill();
    }
    return value;
  };
  /** A number of `count` bits, its high bit first, each read by the chances the bits before it lead to. */
  const tree = (odds, from, count) => {
    let node = 1;
    for (let index = 0; index < count; index += 1) node = node * 2 + bit(odds, from + node);
    return node - (1 << count);
  };
  /** The same with its low bit first. */
  const lowFirst = (odds, from, count) => {
    let node = 1;
    let value = 0;
    for (let index = 0; index < count; index += 1) {
      const read = bit(odds, from + node);
      node = node * 2 + read;
      value += read << index;
    }
    return value;
  };

  const literal = chances(0x300 << (contextBits + Math.floor(properties / 9) % 5));
  const isMatch = chances(12 << 4);
  const isRepeat = chances(12);
  const isOlder = chances(12);
  const isOlderYet = chances(12);
  const isOldest = chances(12);
  const isLongRepeat = chances(12 << 4);
  const slots = chances(4 << 6);
  const middles = chances(115);
  const lows = chances(16);
  const fresh = lengths();
  const repeated = lengths();

  const length = (odds, position) => {
    if (bit(odds.which, 0) === 0) return 2 + tree(odds.short, position << 3, 3);
    if (bit(odds.which, 1) === 0) return 10 + tree(odds.middle, position << 3, 3);
    return 18 + tree(odds.long, 0, 8);
  };
  const distance = (matched) => {
    const slot = tree(slots, Math.min(matched - 2, 3) << 6, 6);
    if (slot < 4) return slot;
    const count = (slot >> 1) - 1;
    const base = (2 + (slot & 1)) * 2 ** count;
    if (slot < 14) return base + lowFirst(middles, base - slot, count);
    return base + plain(count - 4) * 16 + lowFirst(lows, 0, 4);
  };

  let out = Buffer.allocUnsafe(Math.max(1 << 16, stream.length * 4));
  let made = 0;
  const room = (count) => {
    if (made + count <= out.length) return;
    const wider = Buffer.allocUnsafe(out.length * 2);
    out.copy(wider, 0, 0, made);
    out = wider;
  };

  // What the last few steps were, which the chances of the next one depend on, and the last four
  // distances a match was copied from, the latest first.
  let state = 0;
  let [first, second, third, fourth] = [0, 0, 0, 0];
  for (;;) {
    const position = made & positionMask;
    if (bit(isMatch, (state << 4) + position) === 0) {
      const before = made > 0 ? out[made - 1] : 0;
      const from = 0x300 * (((made & placeMask) << contextBits) + (before >> (8 - contextBits)));
      let symbol = 1;
      if (state >= 7) {
        // After a match, the byte that would have carried it on is most likely wrong, and says how.
        let expected = out[made - first - 1];
        while (symbol < 0x100) {
          const wanted = (expected >> 7) & 1;
          expected <<= 1;
          const read = bit(literal, from + ((1 + wanted) << 8) + symbol);
          symbol = symbol * 2 + read;
          if (read !== wanted) break;
        }
      }
      while (symbol < 0x100) symbol = symbol * 2 + bit(literal, from + symbol);
      room(1);
      out[made] = symbol & 0xff;
      made += 1;
      state = state < 4 ? 0 : state < 10 ? state - 3 : state - 6;
      continue;
    }

    let count;
    if (bit(isRepeat, state) === 0) {
      [second, third, fourth] = [first, second, third];
      count = length(fresh, position);
      first = distance(count);
      if (first === ENDED) return out.subarray(0, made);
      state = state < 7 ? 7 : 10;
    } else {
      // From one of the last four distances, which becomes the latest: one byte or a longer match.
      let single = false;
      if (bit(isOlder, state) === 0) single = bit(isLongRepeat, (state << 4) + position) === 0;
      else if (bit(isOlderYet, state) === 0) [first, second] = [second, first];
      else if (bit(isOldest, state) === 0) [first, second, third] = [third, first, second];
      else [first, second, third, fourth] = [fourth, first, second, third];
      count = single ? 1 : length(repeated, position);
      if (state >= 7) state = 11;
      else state = single ? 9 : 8;
    }
    if (first >= made) throw new Error("the LZMA stream copies from before its start");
    room(count);
    for (let index = 0; index < count; index += 1) out[made + index] = out[made + index - first - 1];
    made += count;
  }
}

/**
 * What a Windows installer unpacks, in one piece: its script, with every text it uses, then each file
 * it installs. Refused where it is not packed the way Tauri has NSIS pack one, whole and in LZMA.
 */
export function unpackedInstaller(bytes) {
  const mark = bytes.indexOf(MARK);
  if (mark < 4 || mark + DATA > bytes.length) throw new Error("it is not an installer NSIS made");
  const end = mark - 4 + bytes.readUInt32LE(mark + LENGTH);
  if (end > bytes.length) throw new Error("it is cut short");
  return unpackedLzma(bytes.subarray(mark + DATA, end));
}
