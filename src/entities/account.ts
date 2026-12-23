import type { MailAccountSummaryDto } from "@/shared/ipc/generated/MailAccountSummaryDto";
import type { SignInDto } from "@/shared/ipc/generated/SignInDto";
import type { WorkspaceOverviewDto } from "@/shared/ipc/generated/WorkspaceOverviewDto";

/**
 * The longest name a mailbox goes by that the messages it sends carry whole, in characters: the core
 * signs a message with no more of a name than this. The fields a mailbox's name is typed into take
 * no more, and count a character beyond the first plane as two, so what they let through is never
 * longer than that.
 */
export const LONGEST_SENDER_NAME = 128;

/** A way of signing in on a provider's own page, in the person's browser, rather than with a password. */
export type ThroughTheBrowser = Exclude<SignInDto, "password">;

/** Whether an account signs in through the browser rather than with a password it keeps. */
export function throughTheBrowser(way: SignInDto): way is ThroughTheBrowser {
  return way !== "password";
}

/**
 * The mailboxes, with one of them signing as the core kept its signature. Empty is none, which is
 * a mailbox with no signature at all, as the core sends one.
 */
export function signedAs(
  workspace: WorkspaceOverviewDto,
  accountId: string,
  signature: string,
): WorkspaceOverviewDto {
  return {
    ...workspace,
    accounts: workspace.accounts.map((account) =>
      account.id === accountId
        ? { ...account, signature: signature === "" ? undefined : signature }
        : account,
    ),
  };
}

/**
 * The mailboxes with this one among them: in its place when it is already here, and last when it
 * is not.
 *
 * The form a mailbox is added or corrected in knows nothing of its signature, so the mailbox it
 * hands back carries none: one already here keeps the signature it had, which the core kept too.
 */
export function withAccount(
  workspace: WorkspaceOverviewDto,
  account: MailAccountSummaryDto,
): WorkspaceOverviewDto {
  const here = workspace.accounts.some((one) => one.id === account.id);

  return {
    ...workspace,
    accounts: here
      ? workspace.accounts.map((one) =>
          one.id === account.id ? { ...account, signature: one.signature } : one,
        )
      : [...workspace.accounts, account],
  };
}
