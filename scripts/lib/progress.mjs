// How far a long run has got, and how long it has left, for a script that runs where bash may not.
//
// `scripts/lib/progress.sh` does this for the bash scripts; this one is for a script in JavaScript,
// which Windows runs as it is. The two keep their times in the same file, `target/progress/<run>.tsv`,
// one line a step—its name, the seconds it took the last time it passed, and a count—separated by
// tabs, and say the same lines: which step this is of how many, how long the run has taken and how
// long it has left, and, while a step is quiet, a line saying it is still going, so a quiet screen
// does not read as a hung run.
//
// Nothing here stops a run: a file it cannot read or write leaves the run without an estimate.

import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

/** Seconds between redraws on a terminal, and of quiet before a line anywhere else. */
const EVERY = 5;
const QUIET = 60;

const isCount = (value) => Number.isInteger(value) && value >= 0;

/** `seconds` in words: 45 s, 3 min, 3 min 5 s, 1 h 2 min. */
export function span(seconds) {
  const s = isCount(seconds) ? seconds : 0;
  if (s < 60) return `${s} s`;
  if (s < 3600 && s % 60 === 0) return `${s / 60} min`;
  if (s < 3600) return `${Math.floor(s / 60)} min ${s % 60} s`;
  return `${Math.floor(s / 3600)} h ${Math.floor((s % 3600) / 60)} min`;
}

/** A time still to come, in words, rounded up to the minute. */
export function about(seconds) {
  const s = isCount(seconds) ? seconds : 0;
  if (s < 60) return "under a minute";
  const minutes = Math.ceil(s / 60);
  return minutes < 60 ? `about ${minutes} min` : `about ${Math.floor(minutes / 60)} h ${minutes % 60} min`;
}

/** The times a run kept, by step name; a line that is not a name and a count of seconds is skipped. */
export function timesIn(text) {
  const times = new Map();
  for (const line of text.split(/\r?\n/)) {
    const [name, seconds, count] = line.split("\t");
    if (!name || !/^\d+$/.test(seconds ?? "")) continue;
    times.set(name, { seconds: Number(seconds), count: /^\d+$/.test(count ?? "") ? Number(count) : null });
  }
  return times;
}

function kept(root, run) {
  try {
    return timesIn(readFileSync(join(root, "target", "progress", `${run}.tsv`), "utf8"));
  } catch {
    return new Map();
  }
}

/** How long every step of `run` took the last time each passed here, or null where it kept none. */
export function totalOf(root, run) {
  const times = kept(root, run);
  if (times.size === 0) return null;
  return [...times.values()].reduce((sum, time) => sum + time.seconds, 0);
}

/**
 * A run of steps, named in the order they run, each called a `word`: `step` starts one and ends the
 * one before, `failed` marks the one going now, and `end` closes the run and keeps the time of every
 * step that passed. `relay` passes another program's output through, so the line saying the run is
 * still going comes only while that program is quiet. `copy`, where given, is handed everything
 * said but the line a terminal redraws, for a log.
 */
export function progress(run, word, titles, { root = process.cwd(), out = process.stdout, copy, clock = () => Date.now() } = {}) {
  const terminal = Boolean(out.isTTY);
  const last = kept(root, run);
  const expected = new Map();
  const took = new Map();
  const passed = new Set();
  const began = clock();
  const seconds = (since) => Math.max(0, Math.round((clock() - since) / 1000));
  let at = -1;
  let stepBegan = began;
  let failedHere = false;
  let beat = began;
  let ticker = null;
  let partial = "";
  let file = join(root, "target", "progress", `${run}.tsv`);

  // Everything said goes to `copy` as well, where there is one, but for the redrawn line at the
  // bottom of a terminal, which is gone the moment it is drawn again.
  const write = (text, { redrawn = false } = {}) => {
    out.write(text);
    if (copy && !redrawn) copy(text);
  };

  /** How long the run has taken, and how long it has left with how far through it is, or null. */
  function where() {
    const spent = seconds(began);
    if (at < 0) return { soFar: span(spent), toGo: null };
    let left = 0;
    for (let i = at; i < titles.length; i += 1) {
      const time = expected.has(titles[i]) ? expected.get(titles[i]) : last.get(titles[i])?.seconds;
      if (!isCount(time)) return { soFar: span(spent), toGo: null };
      left += i === at ? Math.max(0, time - seconds(stepBegan)) : time;
    }
    const percent = spent + left > 0 ? Math.min(99, Math.floor((spent * 100) / (spent + left))) : 0;
    return { soFar: span(spent), toGo: `${about(left)} to go · ${percent} %` };
  }

  function stopTicker() {
    if (!ticker) return;
    clearInterval(ticker);
    ticker = null;
    if (terminal) write("\r\u001b[K", { redrawn: true });
  }

  function tick() {
    if (!terminal && clock() - beat < QUIET * 1000) return;
    const { toGo } = where();
    const line = `  … still going, ${span(seconds(stepBegan))}${toGo ? ` · ${toGo}` : ""}`;
    if (terminal) {
      const width = out.columns && out.columns >= 20 ? out.columns : 80;
      write(`\r\u001b[2m${line.slice(0, width - 1)}\u001b[0m\u001b[K`, { redrawn: true });
    } else {
      write(`\u001b[2m${line}\u001b[0m\n`);
      beat = clock();
    }
  }

  function close() {
    stopTicker();
    if (at >= 0) {
      took.set(titles[at], seconds(stepBegan));
      if (!failedHere) passed.add(titles[at]);
    }
    at = -1;
  }

  return {
    /** How long a step will take, from somewhere other than its own last time. */
    expect(title, time) {
      expected.set(title, isCount(time) ? time : null);
    },

    /** The step named begins, and the one before it has ended. */
    step(title) {
      close();
      at = titles.indexOf(title);
      failedHere = false;
      stepBegan = clock();
      beat = stepBegan;
      write(at >= 0 ? `\n\u001b[1m${word} ${at + 1} of ${titles.length} · ${title}\u001b[0m\n` : `\n\u001b[1m${title}\u001b[0m\n`);
      const { soFar, toGo } = where();
      write(`\u001b[2m  ${soFar} in · ${toGo ?? "no estimate yet: every step left has to pass here once first"}\u001b[0m\n`);
      ticker = setInterval(tick, EVERY * 1000);
      ticker.unref?.();
    },

    /** The step going now has failed, so its time is not one to go by. */
    failed() {
      failedHere = true;
    },

    /** Another program's output, passed through a line at a time. */
    relay(text) {
      const lines = (partial + text).split(/(?<=\n)/);
      partial = lines.at(-1).endsWith("\n") ? "" : lines.pop();
      if (lines.length === 0) return;
      if (terminal && ticker) write("\r\u001b[K", { redrawn: true });
      write(lines.join(""));
      beat = clock();
    },

    /** What a program left without an end of line, passed through once it has finished. */
    flush() {
      if (partial) write(`${partial}\n`);
      partial = "";
    },

    /** How long the step named took in this run, in words, or null. */
    timeOf(title) {
      return took.has(title) ? span(took.get(title)) : null;
    },

    /** How long the run has taken, in seconds. */
    elapsed() {
      return seconds(began);
    },

    /** Closes the step going now, as failed unless `status` is 0, and keeps every passed step's time. */
    end(status = 0) {
      if (!file) return;
      if (status !== 0) failedHere = true;
      close();
      const lines = [];
      for (const title of titles) {
        const time = passed.has(title) ? { seconds: took.get(title), count: null } : last.get(title);
        if (time && isCount(time.seconds)) lines.push(`${title}\t${time.seconds}\t${time.count ?? ""}\n`);
      }
      try {
        mkdirSync(join(root, "target", "progress"), { recursive: true });
        const draft = `${file}.${process.pid}`;
        writeFileSync(draft, lines.join(""));
        try {
          renameSync(draft, file);
        } catch {
          rmSync(draft, { force: true });
        }
      } catch {
        // Progress never stops a run.
      }
      file = null;
    },
  };
}
