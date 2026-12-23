import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { I18nProvider } from "@/shared/i18n";
import type { NotUpdatingDto } from "@/shared/ipc/generated/NotUpdatingDto";
import { NotUpdating } from "./NotUpdating";

const NOW = Math.round(Date.now() / 1000);

/** A mailbox whose server could not be reached five minutes after it last updated. */
function mailbox(over: Partial<NotUpdatingDto> = {}): NotUpdatingDto {
  return {
    accountId: "acc-zeta",
    email: "zeta@example.com",
    signsIn: "password",
    why: "offline",
    lastSuccessAt: NOW - 300,
    ...over,
  };
}

function open(accounts: NotUpdatingDto[]) {
  const onTryAgain = vi.fn();
  const onSignInAgain = vi.fn();
  const onClose = vi.fn();
  render(
    <I18nProvider initial="en">
      <NotUpdating
        accounts={accounts}
        onTryAgain={onTryAgain}
        onSignInAgain={onSignInAgain}
        onClose={onClose}
      />
    </I18nProvider>,
  );
  return { onTryAgain, onSignInAgain, onClose };
}

/** What the panel says about one mailbox, found by its address. */
function entry(address: string): HTMLElement {
  const said = screen.getByText(address).closest("li");
  if (said === null) throw new Error(`nothing is said about ${address}`);
  return said;
}

describe("NotUpdating", () => {
  it("names each mailbox by its address, in the order it was given", () => {
    open([
      mailbox({ accountId: "acc-kappa", email: "kappa@example.net" }),
      mailbox(),
    ]);

    const panel = screen.getByRole("dialog", {
      name: "Mailboxes not updating",
    });
    const named = within(panel)
      .getAllByRole("listitem")
      .map((item) => item.firstElementChild?.textContent);
    expect(named).toEqual(["kappa@example.net", "zeta@example.com"]);
  });

  it.each([
    ["offline", "Its server could not be reached or was busy"],
    ["signIn", "Sign-in failed"],
    ["storage", "There was a problem storing its mail on this device"],
    ["other", "Something went wrong while checking it"],
  ] as const)(
    "says why in the words of what happened to it: %s",
    (why, said) => {
      open([mailbox({ why })]);

      expect(entry("zeta@example.com").textContent).toContain(said);
    },
  );

  it("says a mailbox no pass has failed is taking long to check, and offers nothing to do", () => {
    // Reading it again would wait behind the pass still holding it, or for its turn.
    open([mailbox({ why: null })]);

    const said = entry("zeta@example.com");
    expect(said.textContent).toContain("It is taking a long time to check");
    expect(within(said).queryByRole("button")).toBeNull();
  });

  it("says when each last updated, and that one never has rather than giving it a time", () => {
    open([
      mailbox({ accountId: "acc-kappa", email: "kappa@example.net" }),
      mailbox({ lastSuccessAt: null }),
    ]);

    expect(entry("kappa@example.net").textContent).toContain(
      "Last updated 5 minutes ago",
    );
    const never = entry("zeta@example.com").textContent;
    expect(never).toContain("Not updated yet");
    expect(never).not.toContain("Last updated");
  });

  it.each(["offline", "storage", "other"] as const)(
    "reads a mailbox again where it failed for want of its server or its reading: %s",
    (why) => {
      const { onTryAgain, onSignInAgain } = open([mailbox({ why })]);

      fireEvent.click(
        within(entry("zeta@example.com")).getByRole("button", {
          name: "Try again",
        }),
      );

      expect(onTryAgain).toHaveBeenCalledWith("acc-zeta");
      expect(onSignInAgain).not.toHaveBeenCalled();
    },
  );

  it("asks a password account for its password where the sign-in stopped it", () => {
    const { onTryAgain, onSignInAgain } = open([mailbox({ why: "signIn" })]);

    const said = within(entry("zeta@example.com"));
    expect(said.queryByRole("button", { name: "Try again" })).toBeNull();
    fireEvent.click(
      said.getByRole("button", { name: "Enter the password again" }),
    );

    expect(onSignInAgain).toHaveBeenCalledWith("acc-zeta");
    expect(onTryAgain).not.toHaveBeenCalled();
  });

  it("signs an account in again through the browser where that is how it signs in", () => {
    const { onSignInAgain } = open([
      mailbox({ why: "signIn", signsIn: "google" }),
    ]);

    fireEvent.click(
      within(entry("zeta@example.com")).getByRole("button", {
        name: "Sign in again",
      }),
    );

    expect(onSignInAgain).toHaveBeenCalledWith("acc-zeta");
  });

  it("acts on the mailbox whose button was pressed, among several", () => {
    const { onTryAgain } = open([
      mailbox({ accountId: "acc-kappa", email: "kappa@example.net" }),
      mailbox({ accountId: "acc-sigma", email: "sigma@example.org" }),
    ]);

    fireEvent.click(
      within(entry("sigma@example.org")).getByRole("button", {
        name: "Try again",
      }),
    );

    expect(onTryAgain).toHaveBeenCalledTimes(1);
    expect(onTryAgain).toHaveBeenCalledWith("acc-sigma");
  });

  it("goes on Close and on Escape, and nothing else is pressed on the way", () => {
    const { onClose, onTryAgain, onSignInAgain } = open([mailbox()]);

    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(onClose).toHaveBeenCalledTimes(1);

    fireEvent.keyDown(document.activeElement ?? document.body, {
      key: "Escape",
    });
    expect(onClose).toHaveBeenCalledTimes(2);
    expect(onTryAgain).not.toHaveBeenCalled();
    expect(onSignInAgain).not.toHaveBeenCalled();
  });
});
