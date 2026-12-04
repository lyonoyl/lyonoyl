import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type { MailLinkDto } from "./generated/MailLinkDto";
import type { MailLinksShownDto } from "./generated/MailLinksShownDto";
import type { MailLinksTakenDto } from "./generated/MailLinksTakenDto";
import type { PreferencesDto } from "./generated/PreferencesDto";

/**
 * `mailto:` links, as `commands/mail_links.rs` handles them on the other side: the one the system
 * handed over, the one followed in a message, and whether the system hands them here. The window
 * reaches these through the client, which passes them on whole.
 */

/**
 * Hears when the system handed over a mail link. Nothing travels with it: the link is taken with
 * {@link takeArrivedMailLink}, which also finds one handed over before anything listened.
 */
export function onMailLinkArrived(handler: () => void): Promise<() => void> {
  return listen("mail-link:arrived", () => handler());
}

/** The mail link the system handed over and no message was opened for yet, taken once. */
export function takeArrivedMailLink(): Promise<MailLinkDto | null> {
  return invoke<MailLinkDto | null>("take_arrived_mail_link");
}

/** The new message a mail link in the open message asks for, by the name the link is known by. */
export function writeFromLink(name: string): Promise<MailLinkDto> {
  return invoke<MailLinkDto>("write_from_link", { name });
}

/** Which application opens mail links, read from the system on every call. */
export function mailLinksShown(): Promise<MailLinksShownDto> {
  return invoke<MailLinksShownDto>("mail_links_shown");
}

/** Whether the corner of the window offers to open mail links here. */
export function mailLinksOffered(): Promise<boolean> {
  return invoke<boolean>("mail_links_offered");
}

/** Asks the system to hand mail links here, which also answers the corner's offer. */
export function takeMailLinks(): Promise<MailLinksTakenDto> {
  return invoke<MailLinksTakenDto>("take_mail_links");
}

/** That the corner's offer was put away, so it is not made again. */
export function setAskedAboutMailLinks(
  askedAboutMailLinks: boolean,
): Promise<PreferencesDto> {
  return invoke<PreferencesDto>("set_preference", {
    change: { askedAboutMailLinks },
  });
}
