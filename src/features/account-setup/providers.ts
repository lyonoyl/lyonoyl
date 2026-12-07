import type { ComponentType } from "react";

import type { ThroughTheBrowser } from "@/entities/account";
import type { TranslationKey } from "@/shared/i18n";

import { GoogleMark } from "./GoogleMark";

/**
 * What the window shows and says of each provider a person signs in to in the browser.
 *
 * One entry for each way the core can sign in, held to that list by its type: a provider the core
 * gains is a provider the window will not build without, rather than a tile with no name on it.
 */
export const THROUGH_THE_BROWSER: Record<
  ThroughTheBrowser,
  {
    /** Its own mark, which is what a person looks for in a list of providers. */
    Mark: ComponentType<{ className?: string }>;
    /** Its name, on its tile. */
    name: TranslationKey;
    /** Under the name: which mailboxes a person finds there. */
    holds: TranslationKey;
    /** How signing in with it goes, said once its tile is chosen. */
    how: TranslationKey;
  }
> = {
  google: {
    Mark: GoogleMark,
    name: "account.google",
    holds: "account.googleHolds",
    how: "account.googleHow",
  },
};
