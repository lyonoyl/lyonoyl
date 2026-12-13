import { useSyncExternalStore } from "react";

import type { OfferedDto } from "@/shared/ipc/generated/OfferedDto";

/**
 * What the strip in the sidebar is doing about a newer version, as anything else that speaks of
 * updates needs it: offering one, installing one or saying why an install did not happen, or
 * nothing.
 *
 * The strip is where an update is installed, however it was found. The About panel checks when a
 * person asks it to, and what it finds goes to the strip; and it reads what the strip is doing, so
 * a panel opened beside an offer names that offer rather than offering to look again, and a panel
 * opened while one comes down, or beside an install that failed, offers nothing at all.
 */
export type StripOffer = {
  at: "offering" | "installing";
  version: string;
} | null;

let offer: StripOffer = null;
const watchers = new Set<() => void>();

/** Called by the strip whenever what it does about a newer version changes. */
export function sayWhatTheStripOffers(now: StripOffer) {
  if (offer?.at === now?.at && offer?.version === now?.version) return;
  offer = now;
  for (const watcher of watchers) watcher();
}

/** What the strip is doing about a newer version, as it changes. */
export function useStripOffer(): StripOffer {
  return useSyncExternalStore(
    (watcher) => {
      watchers.add(watcher);
      return () => watchers.delete(watcher);
    },
    () => offer,
  );
}

const takers = new Set<(offered: OfferedDto) => void>();
/**
 * An offer found while no strip was there to take it, kept for the first one drawn: the sidebar is
 * drawn under every screen, but not before the window has read what it holds.
 */
let waiting: OfferedDto | null = null;

/** Hands the strip a version somebody found out about by asking. */
export function handToTheStrip(offered: OfferedDto) {
  if (takers.size === 0) {
    waiting = offered;
    return;
  }
  for (const take of takers) take(offered);
}

/** How the strip takes a version found elsewhere. Answers with what stops it taking them. */
export function onHandedToTheStrip(
  take: (offered: OfferedDto) => void,
): () => void {
  takers.add(take);
  if (waiting !== null) {
    const kept = waiting;
    waiting = null;
    take(kept);
  }
  return () => {
    takers.delete(take);
  };
}
