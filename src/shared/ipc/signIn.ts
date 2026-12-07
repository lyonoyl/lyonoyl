import { invoke } from "@tauri-apps/api/core";

import type { MailAccountSummaryDto } from "./generated/MailAccountSummaryDto";
import type { SignInDto } from "./generated/SignInDto";

/**
 * Signing a mailbox in through the person's browser, on its provider's own page, as
 * `commands/sign_in.rs` does on the other side.
 *
 * A sign-in answers once the browser has come back and the mailbox is kept, which is as long as the
 * person takes on the page, or once it is stopped. One runs at a time: starting another stops the
 * one underway, which answers that it was stopped. The window reaches these through the client,
 * which passes them on whole.
 */

/** The ways of signing in through the browser this build offers: none in a build made without. */
export function signInOffered(): Promise<SignInDto[]> {
  return invoke<SignInDto[]>("sign_in_offered");
}

/**
 * Adds the mailbox the person signs in to in their browser, on the page of `way`. `words` is what
 * the browser is left showing once it is back.
 */
export function addSignedInAccount(
  way: SignInDto,
  words: string,
): Promise<MailAccountSummaryDto> {
  return invoke<MailAccountSummaryDto>("add_signed_in_account", {
    way,
    words,
  });
}

/** Signs a mailbox already here in again, in the browser, the way it signs in. */
export function signInAgain(
  accountId: string,
  words: string,
): Promise<MailAccountSummaryDto> {
  return invoke<MailAccountSummaryDto>("sign_in_again", { accountId, words });
}

/** Stops waiting for the sign-in underway, which then answers that it was stopped. */
export function stopSigningIn(): Promise<void> {
  return invoke("stop_signing_in");
}
