import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi, type Mock } from "vitest";

import { ScreenPane } from "@/app/ScreenPane";
import { I18nProvider } from "@/shared/i18n";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import type { MailAccountSummaryDto } from "@/shared/ipc/generated/MailAccountSummaryDto";
import { LONGEST_SENDER_NAME } from "@/entities/account";
import { AccountSetup } from "./AccountSetup";
import type { AccountStep } from "./useAccountSteps";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return {
    ...actual,
    addSignedInAccount: vi.fn(),
    signInAgain: vi.fn(),
    stopSigningIn: vi.fn(),
    listAccountGroups: vi.fn(),
    placeAccountInGroup: vi.fn(),
    removeAccount: vi.fn(),
    nameAccount: vi.fn(),
    addAccount: vi.fn(),
    getAccountSettings: vi.fn(),
    findServerSettings: vi.fn(),
    accountHint: vi.fn(),
    serversHere: vi.fn(),
  };
});

const client = await import("@/shared/ipc/client");
const signingIn = vi.mocked(client.addSignedInAccount);
const again = vi.mocked(client.signInAgain);
const stopping = vi.mocked(client.stopSigningIn);
const groupsRead = vi.mocked(client.listAccountGroups);
const placing = vi.mocked(client.placeAccountInGroup);
const removing = vi.mocked(client.removeAccount);
const naming = vi.mocked(client.nameAccount);
const settingsOf = vi.mocked(client.getAccountSettings);
const hinting = vi.mocked(client.accountHint);
const alike = vi.mocked(client.serversHere);
const looking = vi.mocked(client.findServerSettings);
const adding = vi.mocked(client.addAccount);

/** The product's name as the window writes it: never broken across two lines. */
const PRODUCT = "Lyonoyl\u00a0Mail";

/**
 * What the first screen says Google's page is for, once Google is chosen, as a text query matches it:
 * the query reads every space, the no-break one in the product's name too, as a plain one.
 */
const GOOGLE_HOW =
  "You sign in on Google's own page, in your browser. Lyonoyl Mail never sees your password";

/** What the browser is left showing, as the window hands it to the core. */
const BROWSER_WORDS = `You can close this page and go back to ${PRODUCT}`;

const SIGNED_IN: MailAccountSummaryDto = {
  id: "acc-7",
  email: "zeta@example.com",
  displayName: "Zeta Quorin",
  signsIn: "google",
  canSend: true,
};

const WORK = {
  id: "g1",
  name: "Work",
  place: 0,
  collapsed: false,
  sorting: "manual" as const,
  accounts: [],
};

/** What the window is told once an account is added. */
type Added = (account: MailAccountSummaryDto) => void;

function refused(code: CommandError["code"]): CommandError {
  return { code, message: "core said so", path: null };
}

/** An answer the test gives when it chooses to, so what the screen shows meanwhile can be seen. */
function later<T>() {
  let answer!: (value: T) => void;
  let refuse!: (reason: unknown) => void;
  const promise = new Promise<T>((yes, no) => {
    answer = yes;
    refuse = no;
  });
  return { promise, answer, refuse };
}

/**
 * The screens of adding an account, starting where the mail is chosen, in the pane they ship in and
 * with the arrow back the window gives them.
 */
function renderChoosing({
  onAdded = vi.fn<Added>(),
  onCancel = vi.fn<() => void>(),
  from = null,
}: {
  onAdded?: Mock<Added>;
  onCancel?: Mock<() => void>;
  from?: Parameters<typeof AccountSetup>[0]["from"];
} = {}) {
  const leave: { current: (() => void) | null } = { current: null };

  function Flow() {
    const [step, setStep] = useState<AccountStep>("choose");
    return (
      <ScreenPane
        paneRef={{ current: null }}
        closeLabel="Close this screen"
        onClose={() => leave.current?.()}
        onBack={
          step === "start"
            ? () => setStep("choose")
            : step === "settings"
              ? () => setStep("start")
              : null
        }
        backLabel="Back"
      >
        <AccountSetup
          step={step}
          onStep={setStep}
          offered={["google"]}
          onAdded={onAdded}
          onCancel={onCancel}
          leaveRef={leave}
          from={from}
        />
      </ScreenPane>
    );
  }

  const view = render(
    <I18nProvider initial="en">
      <Flow />
    </I18nProvider>,
  );
  return { onAdded, onCancel, unmount: view.unmount };
}

/** The screen of an account already here that signs in through the browser. */
function renderSignedIn({
  onAdded = vi.fn<Added>(),
  onCancel = vi.fn<() => void>(),
  onRemoved = vi.fn<(accountId: string) => void>(),
  onSaved = vi.fn<Added>(),
  toSignInAgain = true,
}: {
  onAdded?: Mock<Added>;
  onCancel?: Mock<() => void>;
  onRemoved?: Mock<(accountId: string) => void>;
  onSaved?: Mock<Added>;
  /** Opened from a sign-in that lapsed, which is when the screen offers signing in again. */
  toSignInAgain?: boolean;
} = {}) {
  const leave: { current: (() => void) | null } = { current: null };
  render(
    <I18nProvider initial="en">
      <ScreenPane
        paneRef={{ current: null }}
        closeLabel="Close this screen"
        onClose={() => leave.current?.()}
      >
        <AccountSetup
          step="settings"
          onStep={vi.fn()}
          reconnecting="acc-7"
          toSignInAgain={toSignInAgain}
          signsIn="google"
          address="zeta@example.com"
          onAdded={onAdded}
          onSaved={onSaved}
          onCancel={onCancel}
          onRemoved={onRemoved}
          leaveRef={leave}
        />
      </ScreenPane>
    </I18nProvider>,
  );
  return { onAdded, onCancel, onRemoved, onSaved };
}

function tile(name: string): HTMLButtonElement {
  return screen.getByRole("radio", { name }) as HTMLButtonElement;
}

function button(name: string): HTMLButtonElement {
  return screen.getByRole("button", { name }) as HTMLButtonElement;
}

/** Google's tile chosen, as a person chooses it: no tile is chosen as the screen opens. */
function chooseGoogle() {
  fireEvent.click(tile("Google"));
}

beforeEach(() => {
  signingIn.mockReset();
  again.mockReset();
  stopping.mockReset();
  stopping.mockResolvedValue(undefined);
  groupsRead.mockReset();
  groupsRead.mockResolvedValue([]);
  placing.mockReset();
  placing.mockResolvedValue(undefined);
  removing.mockReset();
  removing.mockResolvedValue(undefined);
  naming.mockReset();
  hinting.mockReset();
  hinting.mockResolvedValue(null);
  alike.mockReset();
  alike.mockResolvedValue([]);
  looking.mockReset();
  adding.mockReset();
  settingsOf.mockReset();
  settingsOf.mockResolvedValue({
    email: "zeta@example.com",
    displayName: "Zeta Quorin",
    senderName: "",
    imapHost: "imap.example.com",
    imapPort: 993,
    imapEncryption: "tls",
    imapUsername: "zeta@example.com",
    submission: null,
  });
});

describe("Adding an account, where the mail is", () => {
  it("offers Google by its name, and every other server after it, with neither chosen", () => {
    renderChoosing();

    expect(tile("Google").getAttribute("aria-checked")).toBe("false");
    expect(tile("Other mail server").getAttribute("aria-checked")).toBe(
      "false",
    );
    expect(screen.getAllByRole("radio")).toEqual([
      tile("Google"),
      tile("Other mail server"),
    ]);
    // Continue waits for a tile: a choice made for the person opens Google's page for mail that may
    // be somewhere else.
    expect(button("Continue").disabled).toBe(true);
  });

  it("does nothing on Continue while neither tile is chosen", () => {
    renderChoosing();

    fireEvent.submit(button("Continue").closest("form") as HTMLFormElement);

    expect(signingIn).not.toHaveBeenCalled();
    expect(tile("Google").getAttribute("aria-checked")).toBe("false");
  });

  it("says what Google's page is for once Google is chosen, and keeps the line's room otherwise", () => {
    renderChoosing();
    const how = screen.getByText(GOOGLE_HOW);

    // There and unseen, so choosing a tile moves nothing under it, and unheard.
    expect(how.getAttribute("aria-hidden")).toBe("true");
    expect(how.classList.contains("invisible")).toBe(true);

    chooseGoogle();
    expect(screen.getByText(GOOGLE_HOW)).toBe(how);
    expect(how.getAttribute("aria-hidden")).toBe("false");
    expect(how.classList.contains("invisible")).toBe(false);
    expect(button("Continue").disabled).toBe(false);

    fireEvent.click(tile("Other mail server"));
    expect(screen.getByText(GOOGLE_HOW)).toBe(how);
    expect(how.getAttribute("aria-hidden")).toBe("true");
    expect(how.classList.contains("invisible")).toBe(true);
  });

  it("signs in with Google on Continue, telling the core what the browser is to show", () => {
    const answer = later<MailAccountSummaryDto>();
    signingIn.mockReturnValue(answer.promise);
    renderChoosing();
    chooseGoogle();

    fireEvent.click(button("Continue"));

    expect(signingIn).toHaveBeenCalledTimes(1);
    expect(signingIn).toHaveBeenCalledWith("google", BROWSER_WORDS);
  });

  it("says it is waiting on the browser, and holds the choice still meanwhile", () => {
    signingIn.mockReturnValue(later<MailAccountSummaryDto>().promise);
    renderChoosing();
    chooseGoogle();

    fireEvent.click(button("Continue"));

    expect(screen.getByRole("status").textContent).toBe(
      "Signing in through your browser…",
    );
    expect(button("Continue").disabled).toBe(true);
    // Both tiles in one fieldset, disabled while the browser is out: what the sign-in under way was
    // for cannot be changed under it.
    const choices = tile("Google").closest("fieldset") as HTMLFieldSetElement;
    expect(choices.disabled).toBe(true);
    expect(choices.contains(tile("Other mail server"))).toBe(true);
    expect(button("Cancel").disabled).toBe(false);
  });

  it("puts Cancel beside Continue and the waiting line under them", () => {
    signingIn.mockReturnValue(later<MailAccountSummaryDto>().promise);
    renderChoosing();
    chooseGoogle();

    fireEvent.click(button("Continue"));

    const row = button("Continue").parentElement as HTMLElement;
    expect(button("Cancel").parentElement).toBe(row);
    const status = screen.getByRole("status");
    expect(row.contains(status)).toBe(false);
    expect(
      row.compareDocumentPosition(status) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
  });

  it("asks the core once however often the form is sent", () => {
    signingIn.mockReturnValue(later<MailAccountSummaryDto>().promise);
    renderChoosing();
    chooseGoogle();

    const form = button("Continue").closest("form") as HTMLFormElement;
    fireEvent.submit(form);
    fireEvent.submit(form);
    fireEvent.click(button("Continue"));

    expect(signingIn).toHaveBeenCalledTimes(1);
  });

  it("hands the account it signed in to over to the window", async () => {
    signingIn.mockResolvedValue(SIGNED_IN);
    const { onAdded } = renderChoosing();
    chooseGoogle();

    fireEvent.click(button("Continue"));

    await waitFor(() => expect(onAdded).toHaveBeenCalledWith(SIGNED_IN));
    expect(placing).not.toHaveBeenCalled();
  });

  it("puts the account in the group chosen before the window hears of it", async () => {
    groupsRead.mockResolvedValue([WORK]);
    signingIn.mockResolvedValue(SIGNED_IN);
    const { onAdded } = renderChoosing({
      from: { kind: "group", groupId: "g1" },
    });
    chooseGoogle();

    const group = await screen.findByRole("combobox", { name: "Group" });
    await waitFor(() => expect(group.textContent).toContain("Work"));
    fireEvent.click(button("Continue"));

    await waitFor(() => expect(onAdded).toHaveBeenCalledWith(SIGNED_IN));
    expect(placing).toHaveBeenCalledWith("acc-7", "g1");
    expect(placing.mock.invocationCallOrder[0]).toBeLessThan(
      onAdded.mock.invocationCallOrder[0],
    );
  });

  it("asks for the group whichever tile is chosen, and not again on the form behind the other one", async () => {
    groupsRead.mockResolvedValue([WORK]);
    renderChoosing();

    const group = await screen.findByRole("combobox", { name: "Group" });
    chooseGoogle();
    expect(screen.getByRole("combobox", { name: "Group" })).toBe(group);
    fireEvent.click(tile("Other mail server"));
    expect(screen.getByRole("combobox", { name: "Group" })).toBe(group);

    fireEvent.click(button("Continue"));

    expect(screen.getByLabelText(/^Password/)).toBeTruthy();
    expect(screen.queryByRole("combobox", { name: "Group" })).toBeNull();
  });

  it("puts a mailbox added on the form behind the other tile in the group chosen on the first screen", async () => {
    groupsRead.mockResolvedValue([WORK]);
    looking.mockResolvedValue({
      settings: {
        email: "zeta@example.com",
        displayName: "",
        senderName: "",
        imapHost: "imap.example.com",
        imapPort: 993,
        imapEncryption: "tls",
        imapUsername: "zeta@example.com",
        submission: null,
      },
    });
    const added: MailAccountSummaryDto = {
      id: "acc-1",
      email: "zeta@example.com",
      displayName: "",
      signsIn: "password",
      canSend: false,
    };
    adding.mockResolvedValue(added);
    const { onAdded } = renderChoosing({
      from: { kind: "group", groupId: "g1" },
    });

    const group = await screen.findByRole("combobox", { name: "Group" });
    await waitFor(() => expect(group.textContent).toContain("Work"));
    fireEvent.click(tile("Other mail server"));
    fireEvent.click(button("Continue"));
    fireEvent.change(screen.getByLabelText(/^Email address/), {
      target: { value: "zeta@example.com" },
    });
    fireEvent.change(screen.getByLabelText(/^Password/), {
      target: { value: "secret" },
    });
    fireEvent.click(button("Continue"));

    await waitFor(() => expect(onAdded).toHaveBeenCalledWith(added));
    expect(placing).toHaveBeenCalledWith("acc-1", "g1");
  });

  it("offers no group where there is none to put the account in", async () => {
    renderChoosing();

    await waitFor(() => expect(groupsRead).toHaveBeenCalled());
    expect(screen.queryByRole("combobox", { name: "Group" })).toBeNull();
  });

  it("says why a sign-in failed, and lets it be tried again", async () => {
    signingIn.mockRejectedValue(refused("signInNotGiven"));
    renderChoosing();
    chooseGoogle();

    fireEvent.click(button("Continue"));

    const said = await screen.findByRole("alert");
    expect(said.textContent).toContain("Could not sign in");
    expect(said.textContent).toContain(
      `${PRODUCT} was not given access to your mail. Try again and allow access`,
    );
    expect(screen.getByRole("status").textContent).toBe("");
    expect(button("Continue").disabled).toBe(false);
  });

  it.each([
    ["signInFailed", "The sign-in did not go through. Try again"],
    ["noBrowser", `${PRODUCT} could not open your browser`],
    [
      "signInNotOffered",
      `This copy of ${PRODUCT} was built without Google sign-in`,
    ],
    ["offline", "The mail server could not be reached"],
  ] as const)("says a %s refusal in its own words", async (code, words) => {
    signingIn.mockRejectedValue(refused(code));
    renderChoosing();
    chooseGoogle();

    fireEvent.click(button("Continue"));

    expect((await screen.findByRole("alert")).textContent).toContain(words);
  });

  it("tells a silent bridge apart from a refusal", async () => {
    signingIn.mockRejectedValue(new Error("the bridge is down"));
    renderChoosing();
    chooseGoogle();

    fireEvent.click(button("Continue"));

    expect((await screen.findByRole("alert")).textContent).toContain(
      "The native core did not respond",
    );
  });

  it("says nothing of a sign-in that was stopped: the person stopped it", async () => {
    const answer = later<MailAccountSummaryDto>();
    signingIn.mockReturnValue(answer.promise);
    renderChoosing();
    chooseGoogle();
    fireEvent.click(button("Continue"));

    answer.refuse(refused("cancelled"));

    await waitFor(() => expect(button("Continue").disabled).toBe(false));
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.getByRole("status").textContent).toBe("");
  });

  it("stops waiting on Cancel at once, without waiting for the core to answer", async () => {
    const answer = later<MailAccountSummaryDto>();
    signingIn.mockReturnValue(answer.promise);
    renderChoosing();
    chooseGoogle();
    fireEvent.click(button("Continue"));

    fireEvent.click(button("Cancel"));

    expect(stopping).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("status").textContent).toBe("");
    expect(button("Continue").disabled).toBe(false);

    answer.refuse(refused("cancelled"));
    await Promise.resolve();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("still adds an account whose browser was back before Cancel reached the core", async () => {
    const answer = later<MailAccountSummaryDto>();
    signingIn.mockReturnValue(answer.promise);
    const { onAdded } = renderChoosing();
    chooseGoogle();
    fireEvent.click(button("Continue"));
    fireEvent.click(button("Cancel"));

    answer.answer(SIGNED_IN);

    await waitFor(() => expect(onAdded).toHaveBeenCalledWith(SIGNED_IN));
  });

  it("hides a failure while the other tile is chosen, keeping its room, and shows it again on Google", async () => {
    signingIn.mockRejectedValue(refused("signInFailed"));
    renderChoosing();
    chooseGoogle();
    fireEvent.click(button("Continue"));
    const said = await screen.findByRole("alert");

    fireEvent.click(tile("Other mail server"));

    // Unseen and unheard, and still in its place, so choosing moves nothing.
    expect(screen.queryByRole("alert")).toBeNull();
    expect(said.isConnected).toBe(true);
    expect(said.parentElement?.classList.contains("invisible")).toBe(true);

    chooseGoogle();
    expect(screen.getByRole("alert")).toBe(said);
  });

  it("goes on to the form for a password from the other tile, and back to that tile by the arrow", () => {
    renderChoosing();

    fireEvent.click(tile("Other mail server"));
    fireEvent.click(button("Continue"));

    expect(signingIn).not.toHaveBeenCalled();
    expect(screen.getByLabelText(/^Password/)).toBeTruthy();

    fireEvent.click(button("Back"));

    expect(tile("Other mail server").getAttribute("aria-checked")).toBe("true");
    expect(tile("Google").getAttribute("aria-checked")).toBe("false");
  });

  it("stops the sign-in and leaves when the screen is closed while it waits", () => {
    signingIn.mockReturnValue(later<MailAccountSummaryDto>().promise);
    const { onCancel } = renderChoosing();
    chooseGoogle();
    fireEvent.click(button("Continue"));

    fireEvent.click(button("Close this screen"));

    expect(stopping).toHaveBeenCalledTimes(1);
    expect(onCancel).toHaveBeenCalledTimes(1);
  });

  it("leaves without stopping anything when nothing is waiting", () => {
    const { onCancel } = renderChoosing();

    fireEvent.click(button("Close this screen"));

    expect(onCancel).toHaveBeenCalledTimes(1);
    expect(stopping).not.toHaveBeenCalled();
  });

  it("stops a sign-in still waiting when the screen is taken away", () => {
    signingIn.mockReturnValue(later<MailAccountSummaryDto>().promise);
    const { unmount } = renderChoosing();
    chooseGoogle();
    fireEvent.click(button("Continue"));

    unmount();

    expect(stopping).toHaveBeenCalledTimes(1);
  });

  it("stops nothing when a screen with nothing waiting is taken away", () => {
    const { unmount } = renderChoosing();

    unmount();

    expect(stopping).not.toHaveBeenCalled();
  });
});

describe("An account signed in through the browser, on its own screen", () => {
  it("shows its address, which is not for typing, and the name it goes by, which is", async () => {
    renderSignedIn();

    expect(
      screen.getByRole("heading", { name: "This account" }),
    ).toBeTruthy();
    const address = screen.getByLabelText("Email address") as HTMLInputElement;
    expect(address.value).toBe("zeta@example.com");
    expect(address.readOnly).toBe(true);
    const name = screen.getByLabelText("Display name") as HTMLInputElement;
    await waitFor(() => expect(name.value).toBe("Zeta Quorin"));
    expect(name.disabled).toBe(false);
    expect(name.readOnly).toBe(false);
    expect(screen.queryByLabelText(/Password/)).toBeNull();
    expect(screen.queryByText(/signs in with Google/)).toBeNull();
  });

  it("takes no longer a name than the messages it sends carry whole", async () => {
    renderSignedIn();
    const name = screen.getByLabelText("Display name") as HTMLInputElement;
    await waitFor(() => expect(name.value).toBe("Zeta Quorin"));

    expect(
      (screen.getByLabelText("Sender name") as HTMLInputElement).maxLength,
    ).toBe(LONGEST_SENDER_NAME);
  });

  it("saves the name typed and stays, with nothing left to save", async () => {
    const named = { ...SIGNED_IN, displayName: "Kappa Vandel" };
    naming.mockResolvedValue(named);
    const { onAdded, onSaved } = renderSignedIn();
    const name = screen.getByLabelText("Display name") as HTMLInputElement;
    await waitFor(() => expect(name.value).toBe("Zeta Quorin"));

    fireEvent.change(name, { target: { value: "Kappa Vandel" } });
    fireEvent.click(button("Save"));

    expect(naming).toHaveBeenCalledWith("acc-7", "Kappa Vandel", "");
    await waitFor(() => expect(onSaved).toHaveBeenCalledWith(named));
    // Still this account's screen, holding the name as kept, with Save greyed out until it changes.
    expect(onAdded).not.toHaveBeenCalled();
    expect(screen.getByRole("heading", { name: "This account" })).toBeTruthy();
    expect(name.value).toBe("Kappa Vandel");
    expect(button("Save").disabled).toBe(true);
    expect(again).not.toHaveBeenCalled();
  });

  it("has nothing to save until the name is changed", async () => {
    renderSignedIn();
    const name = screen.getByLabelText("Display name") as HTMLInputElement;
    await waitFor(() => expect(name.value).toBe("Zeta Quorin"));

    expect(button("Save").disabled).toBe(true);
    fireEvent.change(name, { target: { value: "Kappa" } });
    expect(button("Save").disabled).toBe(false);
    // Spaces around the name kept are the same name: the core keeps it without them.
    fireEvent.change(name, { target: { value: "  Zeta Quorin " } });
    expect(button("Save").disabled).toBe(true);
    fireEvent.submit(button("Save").closest("form") as HTMLFormElement);

    expect(naming).not.toHaveBeenCalled();
  });

  it("saves the name its mail is signed with beside the name it is shown by, and stays", async () => {
    const named = { ...SIGNED_IN, senderName: "Ζήτα Κουόριν" };
    naming.mockResolvedValue(named);
    const { onSaved } = renderSignedIn();
    const name = screen.getByLabelText("Display name") as HTMLInputElement;
    await waitFor(() => expect(name.value).toBe("Zeta Quorin"));
    const sender = screen.getByLabelText("Sender name") as HTMLInputElement;

    fireEvent.change(sender, { target: { value: " Ζήτα Κουόριν " } });
    fireEvent.click(button("Save"));

    // Without the spaces around it, and the name it is shown by goes along as it was.
    expect(naming).toHaveBeenCalledWith("acc-7", "Zeta Quorin", "Ζήτα Κουόριν");
    await waitFor(() => expect(onSaved).toHaveBeenCalledWith(named));
    expect(sender.value).toBe("Ζήτα Κουόριν");
    expect(button("Save").disabled).toBe(true);
  });

  it("has nothing to save while the name its mail is signed with is only spaces", async () => {
    renderSignedIn();
    const name = screen.getByLabelText("Display name") as HTMLInputElement;
    await waitFor(() => expect(name.value).toBe("Zeta Quorin"));
    const sender = screen.getByLabelText("Sender name") as HTMLInputElement;

    fireEvent.change(sender, { target: { value: "Kappa" } });
    expect(button("Save").disabled).toBe(false);
    fireEvent.change(sender, { target: { value: "   " } });
    expect(button("Save").disabled).toBe(true);
  });

  it("shows the address in the display name field while the mailbox has no name of its own", async () => {
    settingsOf.mockResolvedValue({
      email: "zeta@example.com",
      displayName: "",
      senderName: "Zeta Quorin",
      imapHost: "imap.example.com",
      imapPort: 993,
      imapEncryption: "tls",
      imapUsername: "zeta@example.com",
      submission: null,
    });
    renderSignedIn();
    const sender = screen.getByLabelText("Sender name") as HTMLInputElement;
    await waitFor(() => expect(sender.value).toBe("Zeta Quorin"));

    const name = screen.getByLabelText("Display name") as HTMLInputElement;
    expect(name.value).toBe("");
    expect(name.placeholder).toBe("zeta@example.com");
  });

  it("offers signing in again only on the screen opened for it", async () => {
    renderSignedIn({ toSignInAgain: false });
    const name = screen.getByLabelText("Display name") as HTMLInputElement;
    await waitFor(() => expect(name.value).toBe("Zeta Quorin"));

    // An account that works: signing it in again would change nothing.
    expect(screen.queryByRole("button", { name: "Sign in again" })).toBeNull();
    expect(button("Save")).toBeTruthy();
    expect(button("Remove this account")).toBeTruthy();
  });

  it("saves nothing over a name it has not read yet", () => {
    settingsOf.mockReturnValue(new Promise(() => {}));
    renderSignedIn();

    expect(button("Save").disabled).toBe(true);
    expect(
      (screen.getByLabelText("Display name") as HTMLInputElement).disabled,
    ).toBe(true);
    fireEvent.submit(button("Save").closest("form") as HTMLFormElement);

    expect(naming).not.toHaveBeenCalled();
  });

  it("says why the name was not saved, and stays with what was typed", async () => {
    naming.mockRejectedValue(refused("storageUnavailable"));
    const { onAdded, onSaved } = renderSignedIn();
    const name = screen.getByLabelText("Display name") as HTMLInputElement;
    await waitFor(() => expect(name.value).toBe("Zeta Quorin"));

    fireEvent.change(name, { target: { value: "Kappa Vandel" } });
    fireEvent.click(button("Save"));

    expect((await screen.findByRole("alert")).textContent).toContain(
      "Could not save",
    );
    expect(onAdded).not.toHaveBeenCalled();
    expect(onSaved).not.toHaveBeenCalled();
    expect(button("Save").disabled).toBe(false);
    expect(name.value).toBe("Kappa Vandel");
  });

  it("puts Cancel beside the button that started the sign-in, and the waiting line under them", () => {
    again.mockReturnValue(later<MailAccountSummaryDto>().promise);
    renderSignedIn();

    fireEvent.click(button("Sign in again"));

    const row = button("Sign in again").parentElement as HTMLElement;
    expect(button("Cancel").parentElement).toBe(row);
    expect(button("Save").disabled).toBe(true);
    const status = screen.getByRole("status");
    expect(row.contains(status)).toBe(false);
    expect(
      row.compareDocumentPosition(status) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
  });

  it("signs it in again in the browser, and hands the account back", async () => {
    again.mockResolvedValue(SIGNED_IN);
    const { onAdded } = renderSignedIn();

    fireEvent.click(button("Sign in again"));

    expect(again).toHaveBeenCalledWith("acc-7", BROWSER_WORDS);
    await waitFor(() => expect(onAdded).toHaveBeenCalledWith(SIGNED_IN));
    expect(placing).not.toHaveBeenCalled();
  });

  it("names the address it had to be when somebody else signed in", async () => {
    again.mockRejectedValue(refused("signedInAsAnother"));
    renderSignedIn();

    fireEvent.click(button("Sign in again"));

    expect((await screen.findByRole("alert")).textContent).toContain(
      "That was a different account. Sign in as zeta@example.com",
    );
  });

  it("waits on the browser with the way to stop, and stops on Cancel", () => {
    again.mockReturnValue(later<MailAccountSummaryDto>().promise);
    renderSignedIn();

    fireEvent.click(button("Sign in again"));
    expect(screen.getByRole("status").textContent).toBe(
      "Signing in through your browser…",
    );
    fireEvent.click(button("Cancel"));

    expect(stopping).toHaveBeenCalledTimes(1);
    expect(button("Sign in again").disabled).toBe(false);
  });

  it("cannot be removed while it is signing in", () => {
    again.mockReturnValue(later<MailAccountSummaryDto>().promise);
    renderSignedIn();

    fireEvent.click(button("Sign in again"));

    expect(button("Remove this account").disabled).toBe(true);
  });

  it("stops signing in and leaves when the screen is closed", () => {
    again.mockReturnValue(later<MailAccountSummaryDto>().promise);
    const { onCancel } = renderSignedIn();
    fireEvent.click(button("Sign in again"));

    fireEvent.click(button("Close this screen"));

    expect(stopping).toHaveBeenCalledTimes(1);
    expect(onCancel).toHaveBeenCalledTimes(1);
  });

  it("asks only for its address to be typed back before it goes, and removes it", async () => {
    const { onRemoved } = renderSignedIn();

    fireEvent.click(button("Remove this account"));
    const dialog = await screen.findByRole("alertdialog");
    expect(dialog.getAttribute("aria-describedby")).toBeNull();
    expect(dialog.querySelectorAll("p")).toHaveLength(0);
    expect(dialog.textContent).not.toContain("Google");

    fireEvent.change(within(dialog).getByRole("textbox"), {
      target: { value: "zeta@example.com" },
    });
    fireEvent.click(within(dialog).getByRole("button", { name: "Remove" }));

    await waitFor(() => expect(onRemoved).toHaveBeenCalledWith("acc-7"));
    expect(removing).toHaveBeenCalledWith("acc-7");
  });
});
