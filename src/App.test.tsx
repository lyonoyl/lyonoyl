import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import {
  Profiler,
  StrictMode,
  useLayoutEffect,
  useState,
  type ReactNode,
} from "react";
import {
  afterAll,
  afterEach,
  beforeAll,
  beforeEach,
  describe,
  expect,
  it,
  vi,
} from "vitest";

import { NOTICE_MS } from "@/features/message-list/filing/FilingNotice";
import { I18nProvider } from "@/shared/i18n";
import { systemHere } from "@/shared/platform";
import { CARRYING_MAIL } from "@/shared/ui/carriedMail";
import type { AccountNodeDto } from "@/shared/ipc/generated/AccountNodeDto";
import type { MailboxTreeDto } from "@/shared/ipc/generated/MailboxTreeDto";
import type { LinkAsked } from "@/shared/ipc/generated/LinkAsked";
import type { MailLinkDto } from "@/shared/ipc/generated/MailLinkDto";
import type { MessageDetailsDto } from "@/shared/ipc/generated/MessageDetailsDto";
import type { PutAwayFromANotice } from "@/shared/ipc/generated/PutAwayFromANotice";
import App from "./App";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return {
    ...actual,
    getPreferences: vi.fn(),
    setTheme: vi.fn(),
    setLookForUpdates: vi.fn(),
    setShareAnonymousData: vi.fn(),
    setWelcomed: vi.fn(),
    getWorkspaceOverview: vi.fn(),
    getMailboxTree: vi.fn(),
    setAccountCollapsed: vi.fn(),
    onMailChanged: vi.fn(),
    onOpenSettings: vi.fn(),
    onUndoAsked: vi.fn(),
    onPutAwayFromANotice: vi.fn(),
    setMenuUndoOffered: vi.fn(),
    setMenuOnlyUnread: vi.fn(),
    onOnlyUnreadAsked: vi.fn(),
    removeAccount: vi.fn(),
    nameAccount: vi.fn(),
    addSignedInAccount: vi.fn(),
    onMailAsked: vi.fn(),
    onTheKeyArrived: vi.fn(),
    markMessageRead: vi.fn(),
    flagMessages: vi.fn(),
    unflagConversations: vi.fn(),
    junkMessages: vi.fn(),
    getNextUnread: vi.fn(),
    archiveMessage: vi.fn(),
    answerAudience: vi.fn(),
    forwardMessage: vi.fn(),
    forgetAttachment: vi.fn(),
    deleteMessage: vi.fn(),
    undoAction: vi.fn(),
    archiveMessages: vi.fn(),
    moveMessage: vi.fn(),
    makeFolder: vi.fn(),
    undoActions: vi.fn(),
    emptyFolder: vi.fn(),
    emptyingTakes: vi.fn(),
    getAccountSettings: vi.fn(),
    getPaneWidths: vi.fn(),
    setPaneWidth: vi.fn(),
    getSidebarFolded: vi.fn(),
    setSidebarFolded: vi.fn(),
    getViewWindow: vi.fn(),
    getMessage: vi.fn(),
    openingMessage: vi.fn(),
    setAsideLocalStorage: vi.fn(),
    syncAccount: vi.fn(),
    restartAfterSettingAside: vi.fn(),
    howThingsAre: vi.fn(),
    whatIsBeingRead: vi.fn(),
    keptDrafts: vi.fn(),
    sentHere: vi.fn(),
    copyOfSent: vi.fn(),
    discardDraft: vi.fn(),
    keepDraft: vi.fn(),
    reopenDraft: vi.fn(),
    noteDraft: vi.fn(),
    forgetNotedDraft: vi.fn(),
    getSecretStoreState: vi.fn(),
    unlockSecrets: vi.fn(),
    whatChanged: vi.fn(),
    changesSeen: vi.fn(),
    onMailLinkArrived: vi.fn(),
    takeArrivedMailLink: vi.fn(),
    mailLinksOffered: vi.fn(),
    writeFromLink: vi.fn(),
    openMessageBody: vi.fn(),
    onMessageLink: vi.fn(),
    openLink: vi.fn(),
    lookForAnUpdate: vi.fn(),
    signInOffered: vi.fn(),
    listAccountGroups: vi.fn(),
    createAccountGroup: vi.fn(),
  };
});


vi.mock("@/app/StorageRecovery", async () => {
  const actual = await vi.importActual<
    typeof import("@/app/StorageRecovery")
  >("@/app/StorageRecovery");
  return { ...actual, startTheWindowAgain: vi.fn() };
});

const client = await import("@/shared/ipc/client");
const preferences = vi.mocked(client.getPreferences);
const overview = vi.mocked(client.getWorkspaceOverview);
const tree = vi.mocked(client.getMailboxTree);

/** The sidebar as the core answers it, read before anything was asked for. */
/** The sidebar as the core tells it, each account saying where archiving files its mail. */
function sidebar(accounts: Omit<AccountNodeDto, "archive">[]): MailboxTreeDto {
  return {
    accounts: accounts.map((account) => ({
      ...account,
      archive: archiveAmong(account.folders),
    })),
    askedThrough: 0,
  };
}
/** Where the core says archiving files an account's mail: its archive, or else its All Mail. */
function archiveAmong(folders: AccountNodeDto["folders"]): string | null {
  const marked = (role: string) =>
    folders.find((folder) => folder.role === role)?.folderId;
  return marked("archive") ?? marked("allMail") ?? null;
}
const window_ = vi.mocked(client.getViewWindow);
const mailChanged = vi.mocked(client.onMailChanged);
const menuOpens = vi.mocked(client.onOpenSettings);
const menuUndoes = vi.mocked(client.onUndoAsked);
const fromNotices = vi.mocked(client.onPutAwayFromANotice);
const menuOffers = vi.mocked(client.setMenuUndoOffered);
const menuChecks = vi.mocked(client.setMenuOnlyUnread);
const menuAsksForUnread = vi.mocked(client.onOnlyUnreadAsked);
const mailAsked = vi.mocked(client.onMailAsked);
const keyArrived = vi.mocked(client.onTheKeyArrived);
const marking = vi.mocked(client.markMessageRead);
const flagging = vi.mocked(client.flagMessages);
const unflagging = vi.mocked(client.unflagConversations);
const junking = vi.mocked(client.junkMessages);
const unreadFor = vi.mocked(client.getNextUnread);
const deleting = vi.mocked(client.deleteMessage);
const archiving = vi.mocked(client.archiveMessage);
const answering = vi.mocked(client.answerAudience);
const forwarding = vi.mocked(client.forwardMessage);
const linkHandedOver = vi.mocked(client.onMailLinkArrived);
const takingTheLink = vi.mocked(client.takeArrivedMailLink);
const offeringLinks = vi.mocked(client.mailLinksOffered);
const writingFrom = vi.mocked(client.writeFromLink);
const messageLinks = vi.mocked(client.onMessageLink);
const openingLink = vi.mocked(client.openLink);
const drawing = vi.mocked(client.openMessageBody);
const updates = vi.mocked(client.lookForAnUpdate);
const undoing = vi.mocked(client.undoAction);
const archivingMany = vi.mocked(client.archiveMessages);
const moving = vi.mocked(client.moveMessage);
const makingFolder = vi.mocked(client.makeFolder);
const undoingMany = vi.mocked(client.undoActions);
const emptying = vi.mocked(client.emptyFolder);
const trashCount = vi.mocked(client.emptyingTakes);
const reading = vi.mocked(client.getMessage);
const opening = vi.mocked(client.openingMessage);
const paneWidths = vi.mocked(client.getPaneWidths);
const keptFolded = vi.mocked(client.getSidebarFolded);
const keepingFolded = vi.mocked(client.setSidebarFolded);
const groupsRead = vi.mocked(client.listAccountGroups);
const makingGroup = vi.mocked(client.createAccountGroup);
const setAside = vi.mocked(client.setAsideLocalStorage);
const restart = vi.mocked(client.restartAfterSettingAside);
const syncing = vi.mocked(client.syncAccount);
const howThings = vi.mocked(client.howThingsAre);
const beingRead = vi.mocked(client.whatIsBeingRead);
const keptHere = vi.mocked(client.keptDrafts);
const sentFromHere = vi.mocked(client.sentHere);
const copyOfSent = vi.mocked(client.copyOfSent);
const throwingAway = vi.mocked(client.discardDraft);
const keeping = vi.mocked(client.keepDraft);
const reopening = vi.mocked(client.reopenDraft);
const noting = vi.mocked(client.noteDraft);
const forgetting = vi.mocked(client.forgetNotedDraft);
const secretStore = vi.mocked(client.getSecretStoreState);
const unlocking = vi.mocked(client.unlockSecrets);
const changes = vi.mocked(client.whatChanged);
const changesRead = vi.mocked(client.changesSeen);
const startingAgain = vi.mocked(
  (await import("@/app/StorageRecovery")).startTheWindowAgain,
);

/** Everything as it should be, which is when the activity line says nothing at all. */
const QUIET = {
  lastSuccessAt: Math.round(Date.now() / 1000) - 120,
  stoppedBy: null,
  notUpdating: [],
  waiting: 0,
  stopped: 0,
  cameBack: 0,
  sending: 0,
};

/** One mailbox connected, so there is something to write from and Compose is drawn. */
const ONE_ACCOUNT = {
  accounts: [
    {
      id: "acc-1",
      email: "user@example.com",
      displayName: "User",
      signsIn: "password" as const,
      canSend: true,
    },
  ],
  isLocalFirst: true,
};

const INBOX = {
  folderId: "1",
  name: "INBOX",
  role: "inbox" as const,
  total: 3,
  unread: 1,
  draftsHere: 0,
  canReceive: true,
  canBeChanged: false,
};

const ACCOUNT = {
  accountId: "acc-1",
  email: "user@example.com",
  displayName: "User",
  collapsed: false,
  place: 0,
  signsIn: "password" as const,
  answered: true,
  unread: 1,
  folders: [INBOX],
};

/** What the settings show for the one account the window starts with. */
const USER_SETTINGS = {
  email: "user@example.com",
  displayName: "User",
  senderName: "",
  imapHost: "imap.example.com",
  imapPort: 993,
  imapEncryption: "tls" as const,
  imapUsername: "user@example.com",
  submission: null,
};

function renderApp() {
  render(
    <I18nProvider initial="en">
      <App />
    </I18nProvider>,
  );
}

/** Opens the menu of the plus at the sidebar's foot, the way a pointer does. */
async function openThePlus() {
  fireEvent.pointerDown(
    await screen.findByRole("button", { name: "Add an account or a group" }),
    { button: 0, ctrlKey: false },
  );
}

/** Starts connecting a mailbox the way the sidebar offers it: the plus, then the line saying so. */
async function connectFromThePlus() {
  await openThePlus();
  fireEvent.click(
    await screen.findByRole("menuitem", { name: "Add account" }),
  );
}

/** What the engine on each system says it is, as far as the window can tell. */
const MAC = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)";
const WINDOWS = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)";
const LINUX = "Mozilla/5.0 (X11; Linux x86_64)";

/** The window says it is running where the test says, for a test about what that system says. */
function runningOn(agent: string) {
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue(agent);
}

afterEach(() => {
  vi.restoreAllMocks();
});

beforeEach(() => {
  preferences.mockResolvedValue({
    theme: "system",
    darkScheme: "graphite",
    lightScheme: "paper",
    appIcon: "ember",
    density: "comfortable",
    language: "en",
    newMailNotice: "inbox",
    noticeShows: { sender: true, subject: true, preview: true },
    showPictures: "whenAsked",
    askBeforeLinks: true,
    lookForUpdates: "notAsked",
    shareAnonymousData: false,
    welcomed: true,
    askedAboutMailLinks: false,
  });
  overview.mockResolvedValue({
    accounts: [],
    isLocalFirst: true,
  });
  tree.mockResolvedValue(sidebar([ACCOUNT]));
  trashCount.mockReset();
  trashCount.mockResolvedValue(0);
  window_.mockResolvedValue({
    rows: [],
    total: 0,
    viewEpoch: "1",
    notAnswering: [],
  });
  mailChanged.mockResolvedValue(() => {});
  copyOfSent.mockReset();
  copyOfSent.mockResolvedValue(null);
  // Unanswered, as every call nobody gives an answer here is: the sidebar then draws every mailbox
  // at its top, as it does before anybody has made a group.
  groupsRead.mockReset();
  groupsRead.mockRejectedValue(new TypeError("nothing answers in a test"));
  makingGroup.mockReset();
  makingGroup.mockResolvedValue("g1");
  // A build made without a provider to sign in to, as most of these tests are about the rest.
  vi.mocked(client.signInOffered).mockResolvedValue([]);
  menuOpens.mockReset();
  menuOpens.mockResolvedValue(() => {});
  menuUndoes.mockReset();
  menuUndoes.mockResolvedValue(() => {});
  fromNotices.mockReset();
  fromNotices.mockResolvedValue(() => {});
  menuOffers.mockReset();
  menuOffers.mockResolvedValue(undefined);
  menuChecks.mockReset();
  menuChecks.mockResolvedValue(undefined);
  menuAsksForUnread.mockReset();
  menuAsksForUnread.mockResolvedValue(() => {});
  mailAsked.mockReset();
  mailAsked.mockResolvedValue(() => {});
  keyArrived.mockReset();
  keyArrived.mockResolvedValue(() => {});
  linkHandedOver.mockReset();
  linkHandedOver.mockResolvedValue(() => {});
  takingTheLink.mockReset();
  takingTheLink.mockResolvedValue(null);
  offeringLinks.mockReset();
  offeringLinks.mockResolvedValue(false);
  writingFrom.mockReset();
  messageLinks.mockReset();
  messageLinks.mockResolvedValue(() => {});
  updates.mockReset();
  updates.mockResolvedValue(null);
  marking.mockReset();
  marking.mockResolvedValue(1);
  flagging.mockReset();
  flagging.mockResolvedValue(undefined);
  junking.mockReset();
  junking.mockImplementation(async (chosen) => chosen);
  unreadFor.mockReset();
  unreadFor.mockResolvedValue(null);
  archiving.mockReset();
  archiving.mockResolvedValue(true);
  reading.mockReset();
  reading.mockResolvedValue(null as never);
  opening.mockReset();
  opening.mockResolvedValue(null);
  paneWidths.mockResolvedValue({ sidebar: null, list: null });
  keptFolded.mockReset();
  keptFolded.mockResolvedValue(false);
  keepingFolded.mockReset();
  keepingFolded.mockResolvedValue(undefined);
  howThings.mockReset();
  howThings.mockResolvedValue(QUIET);
  beingRead.mockReset();
  beingRead.mockResolvedValue({ done: 0, asked: 0, through: 0, of: 0 });
  keptHere.mockReset();
  keptHere.mockResolvedValue([]);
  sentFromHere.mockReset();
  sentFromHere.mockResolvedValue([]);
  // No message has a body to draw, unless a test gives it one.
  drawing.mockReset();
  drawing.mockRejectedValue(new Error("no"));
  throwingAway.mockReset();
  throwingAway.mockResolvedValue(undefined);
  keeping.mockReset();
  keeping.mockResolvedValue(9);
  reopening.mockReset();
  reopening.mockResolvedValue({ files: [], original: null });
  noting.mockReset();
  noting.mockResolvedValue(undefined);
  forgetting.mockReset();
  forgetting.mockResolvedValue(undefined);
  // Reset with the rest, so a count of calls is about the test that makes them.
  answering.mockReset();
  forwarding.mockReset();
  deleting.mockReset();
  vi.mocked(client.forgetAttachment).mockReset();
  vi.mocked(client.forgetAttachment).mockResolvedValue(undefined);
  syncing.mockReset();
  syncing.mockResolvedValue({
    folders: 0,
    arrived: 0,
    updated: 0,
    removed: 0,
    unseenInInbox: 0,
    foldersReset: 0,
    operationsToReresolve: 0,
    operationsFound: 0,
  } as never);
  setAside.mockReset();
  secretStore.mockReset();
  secretStore.mockResolvedValue("system");
  unlocking.mockReset();
  unlocking.mockResolvedValue(undefined);
  changes.mockReset();
  changes.mockResolvedValue(null);
  changesRead.mockReset();
  changesRead.mockResolvedValue(undefined);
  startingAgain.mockReset();
});

describe("application shell", () => {
  it("offers to connect a mailbox from the sidebar", async () => {
    // The entry point cannot live only in the empty state of the list: a workspace with mail in it
    // then has no way to add a second account.
    renderApp();

    await openThePlus();

    expect(
      await screen.findByRole("menuitem", { name: "Add account" }),
    ).toBeTruthy();
  });

  it("keeps offering it once messages are in the list", async () => {
    window_.mockResolvedValue({
      rows: [
        {
          inConversation: 1,
          conversationId: null,
          messageId: "m-1",
          folderId: "1",
          stopped: null,
          subject: "A message",
          sender: "sender@example.com",
          preview: null,
          receivedAt: 1_700_000_000,
          unread: true,
          flagged: false,
          othersFlagged: false,
          leaving: false,
          arriving: false,
        },
      ],
      total: 1,
      viewEpoch: "1",
      notAnswering: [],
    });
    renderApp();

    await openThePlus();

    expect(
      await screen.findByRole("menuitem", { name: "Add account" }),
    ).toBeTruthy();
  });

  it("reads again when the core says something changed", async () => {
    // Mail that arrives on its own is the point of the background pass; a window that only reads
    // when asked would show yesterday's list until someone pressed refresh.
    let announce = (_change: unknown) => {};
    mailChanged.mockImplementation(async (handle) => {
      announce = handle as (change: unknown) => void;
      return () => {};
    });
    renderApp();

    await waitFor(() => expect(mailChanged).toHaveBeenCalled());
    const before = tree.mock.calls.length;

    announce({ accountId: "acc-1", arrived: 1, updated: 0, removed: 0 });

    await waitFor(() => expect(tree.mock.calls.length).toBeGreaterThan(before));
  });

  it("stops listening when the window goes", async () => {
    const stop = vi.fn();
    mailChanged.mockResolvedValue(stop);
    const { unmount } = render(
      <I18nProvider initial="en">
        <App />
      </I18nProvider>,
    );

    await waitFor(() => expect(mailChanged).toHaveBeenCalled());
    unmount();

    await waitFor(() => expect(stop).toHaveBeenCalled());
  });

  it("opens the account widths it was left at", async () => {
    paneWidths.mockResolvedValue({ sidebar: 300, list: 500 });
    renderApp();

    await waitFor(() =>
      expect(
        screen.getByRole("separator", { name: "Resize Mailboxes" })
          .parentElement?.style.width,
      ).toBe("300px"),
    );
  });

  it("opens the account form when it is pressed", async () => {
    renderApp();

    await connectFromThePlus();

    await waitFor(() =>
      expect(
        screen.getByRole("heading", { name: "Connect a mailbox" }),
      ).toBeTruthy(),
    );
  });

  it("moves the corner out from under the window's own buttons", async () => {
    // On a window with no bar of its own, the close, minimise and zoom buttons float over the
    // top-left corner. What sits there has to start below them; the rest of the window gains the
    // height the bar used to take.
    renderApp();
    await screen.findByRole("button", { name: "Connect an email account" });

    const corner = document.querySelector(".under-window-controls");

    expect(
      corner,
      "nothing is marked as sitting under the buttons",
    ).toBeTruthy();
  });

  it("asks about looking for updates on the onboarding and in the settings, and nowhere else", async () => {
    // Settings nobody answered and a window past its welcome: the window behind it asks nothing.
    // The onboarding comes back at the next start for whoever went on without saving, and the
    // settings hold the same box.
    renderApp();

    expect(await screen.findByRole("button", { name: "Settings" })).toBeTruthy();
    expect(screen.queryByText(/updates/i)).toBeNull();
    expect(screen.queryByRole("button", { name: "Yes" })).toBeNull();
  });

  it("offers settings from the part of the window that is always there", async () => {
    // Not from an empty state and not from a menu that only exists once there is mail: a way in
    // that appears later is a way in nobody finds on the first day.
    renderApp();

    const gear = await screen.findByRole("button", { name: "Settings" });

    expect(gear.textContent).toBe("");
    expect(gear.querySelector("svg")).toBeTruthy();
  });

  it("shows the settings screen when it is pressed, and takes the button away", async () => {
    // The button opens and does nothing else. Left on the page beside the screen it opens, it is
    // a second answer to a question nobody is asking -- and the way out is the cross in the
    // corner, which is where it is on every screen.
    renderApp();

    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    expect(
      await screen.findByRole("heading", { name: "Settings" }),
    ).toBeTruthy();

    expect(screen.queryByRole("button", { name: "Settings" })).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Close this screen" }));
    await waitFor(() =>
      expect(screen.queryByRole("heading", { name: "Settings" })).toBeNull(),
    );
    expect(screen.getByRole("button", { name: "Settings" })).toBeTruthy();
  });

  it("leaves the settings by the cross in the corner", async () => {
    // The screen covers the list and the message, and the gear that opened it is behind it. A way
    // out that is only the control a person cannot see is a screen they are stuck on.
    renderApp();

    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    await screen.findByRole("heading", { name: "Settings" });

    const cross = screen.getByRole("button", { name: "Close this screen" });
    // Stuck to the top and taking no height, so it is still there once a long screen has been
    // scrolled and nothing below it has moved to make room. Asserted as the rule rather than as
    // the effect: this runs without layout, so nothing here can scroll.
    const pinned = cross.closest("div.sticky");
    expect(pinned, "the cross is pinned to the top of the pane").toBeTruthy();
    expect(pinned!.className).toContain("h-0");

    fireEvent.click(cross);

    await waitFor(() =>
      expect(screen.queryByRole("heading", { name: "Settings" })).toBeNull(),
    );
    // Gone, not crashed: the window it goes back to is still there.
    expect(screen.getByRole("button", { name: "Settings" })).toBeTruthy();
  });

  it("opens a screen at the top, whatever the last one had been scrolled to", async () => {
    // The screens stand in one place, one after another in the same slot, and React reuses the
    // element between them unless each is told it is a different thing. Going from one straight
    // to the next -- the settings, then the account they open -- carried where the first had been
    // scrolled to into the second, so the second arrived halfway down a page nobody had scrolled.
    overview.mockResolvedValue({
      accounts: [
        {
          id: "acc-1",
          email: "user@example.com",
          displayName: "User",
          signsIn: "password" as const,
          canSend: true,
        },
      ],
      isLocalFirst: true,
    });
    vi.mocked(client.getAccountSettings).mockResolvedValue({
      email: "user@example.com",
      displayName: "User",
      senderName: "",
      imapHost: "imap.example.com",
      imapPort: 993,
      imapEncryption: "tls",
      imapUsername: "user@example.com",
      submission: null,
    });
    renderApp();

    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    const settings = (
      await screen.findByRole("heading", { name: "Settings" })
    ).closest("section");
    expect(settings, "the settings stand in a pane of their own").toBeTruthy();
    settings!.scrollTop = 240;

    fireEvent.click(screen.getByRole("button", { name: "Edit User" }));

    const account = (
      await screen.findByRole("button", { name: "Close this screen" })
    ).closest("section");
    // A pane of its own, not the one just vacated wearing new content: where a screen starts is
    // settled by which element it is, and the offset only follows from that.
    expect(account).not.toBe(settings);
    expect(account!.scrollTop).toBe(0);
  });

  it("does not ask the servers again just because the settings were opened", async () => {
    // The sidebar remembers which accounts it has already asked, and that memory lives in the
    // sidebar. Taken out of the tree and put back, it forgets -- so an account whose folders never
    // arrive was asked again every time somebody opened the settings, with the button turning for
    // each of them and never stopping.
    tree.mockResolvedValue(
      sidebar([
        {
          accountId: "acc-1",
          email: "user@example.com",
          displayName: "User",
          collapsed: false,
          place: 0,
          unread: 0,
          signsIn: "password" as const,
          answered: true,
          // None, so the sidebar asks its server about them -- once.
          folders: [],
        },
      ]),
    );

    renderApp();
    await waitFor(() => expect(syncing).toHaveBeenCalledTimes(1));

    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    await screen.findByRole("heading", { name: "Settings" });
    fireEvent.click(screen.getByRole("button", { name: "Close this screen" }));
    await screen.findByRole("navigation", { name: "Mailboxes" });
    // A second asking would come after the sidebar has read itself again, which is a round trip
    // away. Asserted too soon, this passes on a sidebar that is about to ask.
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });

    expect(syncing).toHaveBeenCalledTimes(1);
  });

  it("puts the parts of the settings where the mailboxes were, and back again", async () => {
    // The folders of an account answer a question nobody is asking with this screen open, and a
    // screen this long needs a way around it. The column beside it is where both of those live.
    renderApp();

    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    await screen.findByRole("heading", { name: "Settings" });

    expect(screen.getByRole("navigation", { name: "Settings" })).toBeTruthy();
    // Out of sight, though still in the tree: what it remembers about which accounts it has
    // already asked has to survive the settings being opened over it.
    expect(screen.queryByRole("navigation", { name: "Mailboxes" })).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Close this screen" }));

    await waitFor(() =>
      expect(screen.queryByRole("navigation", { name: "Settings" })).toBeNull(),
    );
    // The mailboxes are back, rather than the column being left empty.
    expect(screen.getByRole("navigation", { name: "Mailboxes" })).toBeTruthy();
  });

  it("puts the settings over a half-written message and gives it back", async () => {
    // The sidebar stands beside every screen, so the gear can be pressed while a message is being
    // written. The press brings the settings out in front at once, rather than being remembered
    // and showing them by themselves once the message is put away.
    overview.mockResolvedValue({
      accounts: [
        {
          id: "acc-1",
          email: "user@example.com",
          displayName: "User",
          signsIn: "password" as const,
          canSend: true,
        },
      ],
      isLocalFirst: true,
    });
    renderApp();

    // Drawn, and unavailable, while the workspace is still being read: a press then does nothing.
    const compose = await screen.findByRole("button", { name: /^compose$/i });
    await waitFor(() =>
      expect((compose as HTMLButtonElement).disabled).toBe(false),
    );
    fireEvent.click(compose);
    const subject = await screen.findByLabelText(/^subject$/i);
    fireEvent.change(subject, { target: { value: "half a thought" } });

    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    expect(
      await screen.findByRole("heading", { name: "Settings" }),
      "the settings come out in front rather than being remembered silently",
    ).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Close this screen" }));

    // Back to the message, with what was typed still in it.
    expect(
      ((await screen.findByLabelText(/^subject$/i)) as HTMLInputElement).value,
    ).toBe("half a thought");
  });

  it("wears what was stored, colours and all", async () => {
    preferences.mockResolvedValue({
      theme: "dark",
      darkScheme: "nord",
      lightScheme: "gruvboxLight",
      appIcon: "ember",
      density: "compact",
      language: "en",
      newMailNotice: "inbox",
  noticeShows: { sender: true, subject: true, preview: true },
    showPictures: "whenAsked",
    askBeforeLinks: true,
    lookForUpdates: "notAsked",
    shareAnonymousData: false,
    welcomed: true,
    askedAboutMailLinks: false,
    });
    renderApp();

    await waitFor(() => {
      expect(document.documentElement.classList.contains("dark")).toBe(true);
      expect(document.documentElement.getAttribute("data-scheme")).toBe("nord");
      expect(
        document.documentElement.getAttribute("data-light-scheme"),
      ).toBe("gruvboxLight");
    });
  });

  it("names the scheme even while the window is light, so dark arrives already right", async () => {
    // Otherwise the colours would be wrong for the moment between the system turning dark and the
    // application noticing.
    preferences.mockResolvedValue({
      theme: "light",
      darkScheme: "dracula",
      lightScheme: "rosePineDawn",
      appIcon: "ember",
      density: "comfortable",
      language: "en",
      newMailNotice: "inbox",
  noticeShows: { sender: true, subject: true, preview: true },
    showPictures: "whenAsked",
    askBeforeLinks: true,
    lookForUpdates: "notAsked",
    shareAnonymousData: false,
    welcomed: true,
    askedAboutMailLinks: false,
    });
    renderApp();

    await waitFor(() =>
      expect(document.documentElement.getAttribute("data-scheme")).toBe(
        "dracula",
      ),
    );
    expect(document.documentElement.getAttribute("data-light-scheme")).toBe(
      "rosePineDawn",
    );
    expect(document.documentElement.classList.contains("dark")).toBe(false);
  });

  it("puts on the colours chosen in the change that draws the palettes offered for them", async () => {
    // Put on after the window is painted, the side just chosen shows its palettes in the other
    // side's colours for a frame, and the window flickers.
    vi.mocked(client.setTheme).mockResolvedValue({
      theme: "dark",
      darkScheme: "graphite",
      lightScheme: "paper",
      appIcon: "ember",
      density: "comfortable",
      language: "en",
      newMailNotice: "inbox",
      noticeShows: { sender: true, subject: true, preview: true },
      showPictures: "whenAsked",
      askBeforeLinks: true,
      lookForUpdates: "notAsked",
      shareAnonymousData: false,
      welcomed: true,
      askedAboutMailLinks: false,
    });
    // A profiler hears of each change after the effects that run before painting, and before the
    // ones that run after it.
    const changes: Array<{ palettes: boolean; colours: boolean }> = [];
    render(
      <I18nProvider initial="en">
        <Profiler
          id="window"
          onRender={() =>
            changes.push({
              palettes: document.body.textContent?.includes("Dark colors") ?? false,
              colours: document.documentElement.classList.contains("dark"),
            })
          }
        >
          <App />
        </Profiler>
      </I18nProvider>,
    );
    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    fireEvent.click(await screen.findByRole("button", { name: "Dark" }));

    await screen.findByRole("group", { name: "Dark colors" });
    const withThePalettes = changes.filter((change) => change.palettes);
    expect(withThePalettes.length).toBeGreaterThan(0);
    expect(withThePalettes.every((change) => change.colours)).toBe(true);
  });

  it("offers a way out when the local files will not open, instead of a notice about it", async () => {
    // Refusing to destroy what somebody wrote is right. Leaving them with a window that says so
    // and offers nothing is a different thing: the application becomes a description of its own
    // trouble, and a person who cannot get past it cannot even reach their settings.
    const broken = {
      code: "storageUnavailable",
      message: "The local database could not be opened",
      path: "/somewhere/profile.sqlite3",
    };
    overview.mockRejectedValue(broken);
    preferences.mockRejectedValue(broken);
    setAside.mockResolvedValue({
      moved: ["/somewhere/profile.sqlite3.set-aside-1"],
    });

    renderApp();

    await screen.findByText(/local storage is unavailable/i);

    // The explanation under the button is read before the button is pressed, so it is the last
    // thing that can still lie. It told people to quit and start the app again — advice for a
    // build that did not restart itself, kept next to one that does, which is two instructions
    // for one press and the reason somebody follows neither.
    expect(screen.queryByText(/start the app again afterwards/i)).toBeNull();

    fireEvent.click(await screen.findByRole("button", { name: /start fresh/i }));

    await waitFor(() => expect(setAside).toHaveBeenCalled());
    expect(
      await screen.findByText(/somewhere\/profile\.sqlite3\.set-aside-1/),
    ).toBeTruthy();
    // A path reads left to right in every language.
    expect(
      screen
        .getByText(/somewhere\/profile\.sqlite3\.set-aside-1/)
        .getAttribute("dir"),
    ).toBe("ltr");

    // What the person is left reading, which is the thing that was wrong: the advice about a file
    // that is no longer in the way stayed on screen under the answer, so two instructions
    // contradicted each other and neither said what to do next.
    expect(screen.queryByText(/quit the app and check/i)).toBeNull();
    expect(screen.queryByText(/could not be opened/i)).toBeNull();
    expect(screen.queryByRole("button", { name: /start fresh/i })).toBeNull();
    await waitFor(() => expect(restart).toHaveBeenCalled());
  });

  it("says a newer version wrote the files and offers nothing that moves them", async () => {
    // Going back to an older build is not damage. The newer version reads these files as they are,
    // and setting them aside would leave it a fresh, empty profile to find instead — so the screen
    // names the file, says which version opens it, and stops there.
    const newer = {
      code: "storageFromANewerBuild",
      message: "the database was written by a newer build, at version 23",
      path: "/somewhere/profile.sqlite3",
    };
    overview.mockRejectedValue(newer);
    preferences.mockRejectedValue(newer);
    // Refused the same way: everything that asks storage is told what the screen is told, and the
    // sidebar says nothing beside a screen that says it all.
    tree.mockRejectedValue(newer);

    renderApp();

    const screenOf = await screen.findByRole("alert");
    expect(screenOf.textContent).toMatch(
      /a newer version of lyonoyl\smail wrote a file this version does not open/i,
    );
    expect(screenOf.textContent).toContain("/somewhere/profile.sqlite3");
    expect(screenOf.textContent).toMatch(/nothing in it has been changed/i);
    expect(screen.getAllByText("/somewhere/profile.sqlite3")).toHaveLength(1);
    // A path reads left to right in every language.
    expect(
      screen.getByText("/somewhere/profile.sqlite3").getAttribute("dir"),
    ).toBe("ltr");
    // The advice for a damaged file, and the way out that would cost the newer version its files.
    expect(screen.queryByText(/check that the file above is readable/i)).toBeNull();
    expect(screen.queryByRole("button", { name: /start fresh/i })).toBeNull();
    expect(setAside).not.toHaveBeenCalled();
  });

  it("names one account's file a newer version wrote beside a recovery screen up for something else", async () => {
    // The profile opened, so the screen is about whatever else went wrong and says nothing of the
    // account's file. The sidebar is the one place left to name it.
    const damaged = {
      code: "storageCorrupted",
      message: "an account row this build cannot read",
      path: null,
    };
    overview.mockRejectedValue(damaged);
    preferences.mockRejectedValue(damaged);
    tree.mockRejectedValue({
      code: "storageFromANewerBuild",
      message: "the database was written by a newer build, at version 28",
      path: "/somewhere/accounts/3.sqlite3",
    });

    renderApp();

    expect(await screen.findByText("/somewhere/accounts/3.sqlite3")).toBeTruthy();
    expect(
      screen.getByText(
        /a newer version of lyonoyl\smail wrote a file this version does not open/i,
      ),
    ).toBeTruthy();
  });

  it("says what Start fresh costs without naming a store, on a device whose secrets are in a file", async () => {
    // What it leaves behind is the same whichever store the passwords are in, and naming one is
    // naming a keyring to somebody who has none.
    runningOn(LINUX);
    const broken = {
      code: "storageUnavailable",
      message: "The local database could not be opened",
      path: "/somewhere/profile.sqlite3",
    };
    overview.mockRejectedValue(broken);
    preferences.mockRejectedValue(broken);
    tree.mockRejectedValue(broken);
    secretStore.mockResolvedValue("unlocked");

    renderApp();

    expect(
      await screen.findByText(/restarts itself with no accounts/i),
    ).toBeTruthy();
    expect(screen.queryByText(/keyring/i)).toBeNull();
  });

  it("offers to choose the master password from the recovery screen when there is no file yet", async () => {
    runningOn(LINUX);
    const waiting = {
      code: "storageKeyUnavailable",
      message: "The key this device keeps its mail under could not be read.",
      path: "/somewhere/profile.sqlite3",
    };
    overview.mockRejectedValue(waiting);
    preferences.mockRejectedValue(waiting);
    tree.mockRejectedValue(waiting);
    secretStore.mockResolvedValue("needsChoosing");

    renderApp();

    fireEvent.click(
      within(await screen.findByRole("dialog")).getByRole("button", {
        name: /not now/i,
      }),
    );
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

    const recovery = await screen.findByRole("alert");
    expect(
      await within(recovery).findByRole("button", { name: /set password/i }),
    ).toBeTruthy();
    // There is no file yet and no databases either: no keyring is named, no path, and nothing
    // offers to set aside what is not there.
    expect(within(recovery).queryByText(/system keyring/i)).toBeNull();
    expect(within(recovery).queryByText(/profile\.sqlite3/)).toBeNull();
    expect(
      within(recovery).queryByRole("button", { name: /start fresh/i }),
    ).toBeNull();
  });

  it("says the file holds no key for the databases when it is open, and leaves a way out", async () => {
    // A file of secrets open, and databases beside it written under a key it does not hold. Nothing
    // here can be unlocked again, and no keyring is worth starting: a device with a file reads its
    // key from nowhere else. What is left is setting the files aside.
    runningOn(LINUX);
    const waiting = {
      code: "storageKeyUnavailable",
      message: "The key this device keeps its mail under could not be read.",
      path: "/somewhere/profile.sqlite3",
    };
    overview.mockRejectedValue(waiting);
    preferences.mockRejectedValue(waiting);
    tree.mockRejectedValue(waiting);
    secretStore.mockResolvedValue("unlocked");

    renderApp();

    const recovery = await screen.findByRole("alert");
    expect(
      await within(recovery).findByText(
        /is not in the file your master password opens/i,
      ),
    ).toBeTruthy();
    // The files Start fresh sets aside are named — the sentence calls them the file above — and
    // no keyring is: a device with a file looks for its key nowhere else.
    expect(within(recovery).getByText(/profile\.sqlite3/)).toBeTruthy();
    expect(within(recovery).queryByText(/keyring/i)).toBeNull();
    expect(
      within(recovery).queryByRole("button", { name: /^unlock$/i }),
    ).toBeNull();
    expect(
      within(recovery).getByRole("button", { name: /start fresh/i }),
    ).toBeTruthy();
    expect(
      within(recovery).getByText(/restarts itself with no accounts/i),
    ).toBeTruthy();
  });

  it("opens the window again once the master password has opened what waited for it", async () => {
    // A device with no store of its own keeps the key its databases are written under in the file
    // the master password opens. Until then nothing the window asks for can be read, and once it is
    // open, everything the window read at its start was read from nothing.
    const waiting = {
      code: "storageKeyUnavailable",
      message: "The key this device keeps its mail under could not be read.",
      path: "/somewhere/profile.sqlite3",
    };
    overview.mockRejectedValue(waiting);
    preferences.mockRejectedValue(waiting);
    tree.mockRejectedValue(waiting);
    secretStore.mockResolvedValue("needsUnlocking");

    renderApp();

    const panel = await screen.findByRole("dialog");
    fireEvent.change(within(panel).getByLabelText(/master password/i), {
      target: { value: "correct horse battery staple" },
    });
    fireEvent.click(within(panel).getByRole("button", { name: /^unlock$/i }));

    await waitFor(() => expect(startingAgain).toHaveBeenCalled());
    expect(unlocking).toHaveBeenCalledWith("correct horse battery staple");
  });

  it("opens the window again when the master password is given before the window has its answer", async () => {
    // What the window holds then is nothing yet rather than a failure. The databases open all the
    // same, and the answer it is still waiting for was asked for before they did.
    overview.mockReturnValue(new Promise(() => {}));
    preferences.mockReturnValue(new Promise(() => {}));
    secretStore.mockResolvedValue("needsUnlocking");

    renderApp();

    const panel = await screen.findByRole("dialog");
    fireEvent.change(within(panel).getByLabelText(/master password/i), {
      target: { value: "correct horse battery staple" },
    });
    fireEvent.click(within(panel).getByRole("button", { name: /^unlock$/i }));

    await waitFor(() => expect(startingAgain).toHaveBeenCalled());
  });

  it("offers the master password again from the recovery screen once it was put off", async () => {
    // Put off, the panel goes, and what is left is the recovery screen. On a device with no store
    // of its own its advice about a store is advice about something that is not there, and the one
    // thing that opens the databases is the password.
    runningOn(LINUX);
    const waiting = {
      code: "storageKeyUnavailable",
      message: "The key this device keeps its mail under could not be read.",
      path: "/somewhere/profile.sqlite3",
    };
    overview.mockRejectedValue(waiting);
    preferences.mockRejectedValue(waiting);
    tree.mockRejectedValue(waiting);
    secretStore.mockResolvedValue("needsUnlocking");

    renderApp();

    fireEvent.click(
      within(await screen.findByRole("dialog")).getByRole("button", {
        name: /not now/i,
      }),
    );
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

    const recovery = await screen.findByRole("alert");
    // What the screen says is about the file this device has, not a keyring it does not — and the
    // key is only closed in it, so nothing offers to set the databases aside.
    expect(
      await within(recovery).findByText(/are in a file on this device/i),
    ).toBeTruthy();
    expect(within(recovery).queryByText(/system keyring/i)).toBeNull();
    expect(within(recovery).queryByText(/allow access/i)).toBeNull();
    expect(within(recovery).queryByText(/profile\.sqlite3/)).toBeNull();
    expect(
      within(recovery).queryByRole("button", { name: /start fresh/i }),
    ).toBeNull();
    fireEvent.click(
      await within(recovery).findByRole("button", { name: /^unlock$/i }),
    );

    expect(await screen.findByRole("dialog")).toBeTruthy();
  });

  it("does not answer a press on settings with silence when there are none to show", async () => {
    // Appearance and language live in the file that will not open, so there is nothing to show.
    // Said by the control being unavailable rather than by it doing nothing.
    const broken = {
      code: "storageUnavailable",
      message: "The local database could not be opened",
      path: null,
    };
    overview.mockRejectedValue(broken);
    preferences.mockRejectedValue(broken);

    renderApp();

    await screen.findByText(/local storage is unavailable/i);
    // Unavailable is only half of it: a person still has to find out why, or the control simply
    // looks broken. The reason is the button's name, which is reachable by a screen reader and by
    // a keyboard — unlike a tooltip on a control that takes no pointer events.
    const gear = screen.getByRole("button", {
      name: /kept in the local database/i,
    });
    expect((gear as HTMLButtonElement).disabled).toBe(true);
    // And a hint for a mouse, which is the one reader the name does not reach: a disabled control
    // takes no pointer events, so the span around it takes them instead.
    const hint = gear.closest("span[data-state]");
    expect(hint).toBeTruthy();
    // The span is what stands in the foot, over the button that folds the sidebar.
    const fold = screen.getByRole("button", { name: "Collapse the sidebar" });
    expect(hint!.parentElement).toBe(fold.parentElement);
    expect(hint!.nextElementSibling).toBe(fold);
  });

  it("opens the inbox, not whichever folder the server named first", async () => {
    // A server lists its mailboxes in whatever order it likes, and the one this is developed
    // against lists INBOX last. Opened by position, a person landed in Archive or Sent -- with
    // mail in it -- while the inbox they came for sat unread and unopened.
    tree.mockResolvedValue(
      sidebar([
        {
          accountId: "acc-1",
          email: "user@example.com",
          displayName: "User",
          collapsed: false,
          place: 0,
          unread: 0,
          signsIn: "password" as const,
          answered: true,
          folders: [
            {
              folderId: "10",
              name: "Sent",
              role: "sent",
              total: 2,
              unread: 0,
              draftsHere: 0,
              canReceive: false,
              canBeChanged: false,
            },
            {
              folderId: "11",
              name: "INBOX",
              role: "inbox",
              total: 16,
              unread: 3,
              draftsHere: 0,
              canReceive: true,
              canBeChanged: false,
            },
          ],
        },
      ]),
    );

    renderApp();
    await screen.findByRole("button", { name: /connect|add/i });

    // The sidebar names the inbox by its role, so a server that lists it last is still the folder
    // that opens -- which is the order every server this ships against happens to use.
    const inbox = await screen.findByRole("button", { name: /inbox/i });
    await waitFor(() =>
      expect(inbox.getAttribute("aria-current")).toBe("true"),
    );
  });

  it("starts adding a mailbox with the three things a person knows", async () => {
    // Adding one is a short screen first and the long form only for the mailbox nobody can answer
    // for. Opened straight onto twelve fields, it is a window people close at the fourth.
    renderApp();

    await connectFromThePlus();

    expect(await screen.findByLabelText(/^Email address$/)).toBeTruthy();
    expect(screen.queryByLabelText(/^Server address$/)).toBeNull();
    // Nothing behind it yet, so nothing to go back to -- but always a way out.
    expect(screen.queryByRole("button", { name: "Back" })).toBeNull();
    expect(
      screen.getByRole("button", { name: "Close this screen" }),
    ).toBeTruthy();
  });

  it("starts adding a mailbox with where the mail is, in a build that signs in to Google", async () => {
    vi.mocked(client.signInOffered).mockResolvedValue(["google"]);
    renderApp();
    await waitFor(() => expect(client.signInOffered).toHaveBeenCalled());

    await connectFromThePlus();

    const google = await screen.findByRole("radio", { name: "Google" });
    // Neither chosen as the screen opens: where the mail is is the person's to say.
    expect(google.getAttribute("aria-checked")).toBe("false");
    expect(
      screen
        .getByRole("radio", { name: "Other mail server" })
        .getAttribute("aria-checked"),
    ).toBe("false");
    expect(screen.queryByLabelText(/^Email address$/)).toBeNull();
    // The first screen: nothing behind it.
    expect(screen.queryByRole("button", { name: "Back" })).toBeNull();

    // Every other server is the form a person knows, and the arrow walks back from it.
    fireEvent.click(screen.getByRole("radio", { name: "Other mail server" }));
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByLabelText(/^Email address$/)).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    expect(
      (await screen.findByRole("radio", { name: "Other mail server" })).getAttribute(
        "aria-checked",
      ),
    ).toBe("true");
  });

  it("leaves the empty window for the mailbox a Google sign-in just added", async () => {
    // Whether there is anything to show is the window's own list of accounts: a mailbox signed in
    // and left out of it keeps the window asking for a first one, with the mailbox already there.
    vi.mocked(client.signInOffered).mockResolvedValue(["google"]);
    vi.mocked(client.addSignedInAccount).mockResolvedValue({
      id: "acc-2",
      email: "zeta@example.com",
      displayName: "Zeta Quorin",
      signsIn: "google",
      canSend: true,
    });
    renderApp();

    fireEvent.click(
      await screen.findByRole("button", { name: "Connect an email account" }),
    );
    fireEvent.click(await screen.findByRole("radio", { name: "Google" }));
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));

    await waitFor(() =>
      expect(screen.queryByRole("radio", { name: "Google" })).toBeNull(),
    );
    expect(screen.queryByText("Connect your first mailbox")).toBeNull();
    expect(client.addSignedInAccount).toHaveBeenCalledTimes(1);
  });

  it("shows a new mailbox's folders and mail once the core says its inbox is written, with the rest still being read", async () => {
    // A first pass writes the inbox down and then reads every other folder, which a server slow to
    // answer each command takes a minute over: what is there is shown when the core says so, not
    // when the pass the sidebar asked for ends.
    let announce = (_change: unknown) => {};
    mailChanged.mockImplementation(async (handle) => {
      announce = handle as (change: unknown) => void;
      return () => {};
    });
    vi.mocked(client.signInOffered).mockResolvedValue(["google"]);
    vi.mocked(client.addSignedInAccount).mockResolvedValue({
      id: "acc-2",
      email: "zeta@example.com",
      displayName: "Zeta Quorin",
      signsIn: "google",
      canSend: true,
    });
    const zeta = {
      accountId: "acc-2",
      email: "zeta@example.com",
      displayName: "Zeta Quorin",
      collapsed: false,
      place: 0,
      unread: 0,
      signsIn: "google" as const,
      answered: true,
    };
    tree.mockResolvedValue(sidebar([{ ...zeta, folders: [] }]));
    // The pass the sidebar asks for goes on for the whole of this test.
    syncing.mockImplementation(() => new Promise(() => {}));
    renderApp();

    fireEvent.click(
      await screen.findByRole("button", { name: "Connect an email account" }),
    );
    fireEvent.click(await screen.findByRole("radio", { name: "Google" }));
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByText("Reading folders…")).toBeTruthy();
    await waitFor(() => expect(syncing).toHaveBeenCalledWith("acc-2"));

    tree.mockResolvedValue(
      sidebar([
        {
          ...zeta,
          folders: [
            {
              folderId: "21",
              name: "INBOX",
              role: "inbox",
              total: 4,
              unread: 4,
              draftsHere: 0,
              canReceive: true,
              canBeChanged: false,
            },
          ],
        },
      ]),
    );
    const listReadBefore = window_.mock.calls.length;
    announce({ accountId: "acc-2", arrived: 4, updated: 0, removed: 0 });

    expect(await screen.findByRole("button", { name: /inbox/i })).toBeTruthy();
    expect(screen.queryByText("Reading folders…")).toBeNull();
    // The list beside it reads the new mail now, from the same pass, which has not ended.
    await waitFor(() =>
      expect(window_.mock.calls.length).toBeGreaterThan(listReadBefore),
    );
    expect(syncing).toHaveBeenCalledTimes(1);
  });

  it("opens an account that signs in with Google on its own screen, with nothing to type", async () => {
    vi.mocked(client.signInOffered).mockResolvedValue(["google"]);
    overview.mockResolvedValue({
      ...ONE_ACCOUNT,
      accounts: [
        {
          id: "acc-2",
          email: "zeta@example.com",
          displayName: "Zeta Quorin",
          signsIn: "google" as const,
          canSend: true,
        },
      ],
    });
    vi.mocked(client.getAccountSettings).mockResolvedValue({
      ...USER_SETTINGS,
      email: "zeta@example.com",
      displayName: "Zeta Quorin",
      senderName: "",
      imapUsername: "zeta@example.com",
    });
    renderApp();

    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    fireEvent.click(
      await screen.findByRole("button", { name: "Edit Zeta Quorin" }),
    );

    expect(
      await screen.findByRole("button", { name: "Remove this account" }),
    ).toBeTruthy();
    // Opened to be changed, not signed in again: an account that works is not offered it.
    expect(screen.queryByRole("button", { name: "Sign in again" })).toBeNull();
    expect(document.getElementById("account-password")).toBeNull();
    expect(screen.queryByRole("button", { name: "Back" })).toBeNull();
    expect(
      screen.getByRole("button", { name: "Remove this account" }),
    ).toBeTruthy();
  });

  it("opens a Google account Google no longer lets in on its own screen, offering to sign it in again", async () => {
    vi.mocked(client.signInOffered).mockResolvedValue(["google"]);
    overview.mockResolvedValue({
      ...ONE_ACCOUNT,
      accounts: [
        {
          id: "acc-2",
          email: "zeta@example.com",
          displayName: "Zeta Quorin",
          signsIn: "google" as const,
          canSend: true,
        },
      ],
    });
    tree.mockResolvedValue(
      sidebar([
        {
          accountId: "acc-2",
          email: "zeta@example.com",
          displayName: "Zeta Quorin",
          collapsed: false,
          place: 0,
          unread: 0,
          signsIn: "google" as const,
          answered: true,
          // None, so the sidebar asks for them, and Google no longer lets the account in.
          folders: [],
        },
      ]),
    );
    syncing.mockRejectedValue({ code: "unauthorized", message: "", path: null });
    vi.mocked(client.getAccountSettings).mockResolvedValue({
      ...USER_SETTINGS,
      email: "zeta@example.com",
      displayName: "Zeta Quorin",
      senderName: "",
      imapUsername: "zeta@example.com",
    });
    renderApp();

    const lapsed = await screen.findByRole("alert");
    expect(lapsed.textContent).toContain("zeta@example.com is no longer signed in");
    fireEvent.click(within(lapsed).getByRole("button", { name: "Sign in again" }));

    const form = await screen.findByRole("form", { name: "This account" });
    expect(within(form).getByRole("button", { name: "Sign in again" })).toBeTruthy();
  });

  it("opens a mailbox the line at the foot says is signed out on its own screen, offering to sign it in again", async () => {
    // The sidebar has nothing to say about it: the line is what says which mailbox stopped.
    vi.mocked(client.signInOffered).mockResolvedValue(["google"]);
    overview.mockResolvedValue({
      ...ONE_ACCOUNT,
      accounts: [
        {
          id: "acc-2",
          email: "zeta@example.com",
          displayName: "Zeta Quorin",
          signsIn: "google" as const,
          canSend: true,
        },
      ],
    });
    tree.mockResolvedValue(
      sidebar([
        {
          accountId: "acc-2",
          email: "zeta@example.com",
          displayName: "Zeta Quorin",
          collapsed: false,
          place: 0,
          unread: 0,
          signsIn: "google" as const,
          answered: true,
          folders: [],
        },
      ]),
    );
    howThings.mockResolvedValue({
      ...QUIET,
      stoppedBy: "signIn",
      notUpdating: [
        {
          accountId: "acc-2",
          email: "zeta@example.com",
          signsIn: "google",
          why: "signIn",
          lastSuccessAt: null,
        },
      ],
    });
    vi.mocked(client.getAccountSettings).mockResolvedValue({
      ...USER_SETTINGS,
      email: "zeta@example.com",
      displayName: "Zeta Quorin",
      senderName: "",
      imapUsername: "zeta@example.com",
    });
    renderApp();

    fireEvent.click(
      await screen.findByRole("button", {
        name: /^Sign-in failed — last updated/,
      }),
    );
    const panel = screen.getByRole("dialog", {
      name: "Mailboxes not updating",
    });
    fireEvent.click(
      within(panel).getByRole("button", { name: "Sign in again" }),
    );

    const form = await screen.findByRole("form", { name: "This account" });
    expect(
      within(form).getByRole("button", { name: "Sign in again" }),
    ).toBeTruthy();
    expect(
      screen.queryByRole("dialog", { name: "Mailboxes not updating" }),
    ).toBeNull();
  });

  it("keeps a Google account's screen open once its name is saved, and reads the sidebar again", async () => {
    vi.mocked(client.signInOffered).mockResolvedValue(["google"]);
    const google = {
      id: "acc-2",
      email: "zeta@example.com",
      displayName: "Zeta Quorin",
      signsIn: "google" as const,
      canSend: true,
    };
    overview.mockResolvedValue({ ...ONE_ACCOUNT, accounts: [google] });
    vi.mocked(client.getAccountSettings).mockResolvedValue({
      ...USER_SETTINGS,
      email: "zeta@example.com",
      displayName: "Zeta Quorin",
      senderName: "",
      imapUsername: "zeta@example.com",
    });
    vi.mocked(client.nameAccount).mockResolvedValue({ ...google, displayName: "Work" });
    renderApp();

    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    fireEvent.click(
      await screen.findByRole("button", { name: "Edit Zeta Quorin" }),
    );
    const name = (await screen.findByLabelText("Display name")) as HTMLInputElement;
    await waitFor(() => expect(name.value).toBe("Zeta Quorin"));
    const readBefore = tree.mock.calls.length;

    fireEvent.change(name, { target: { value: "Work" } });
    fireEvent.click(screen.getByRole("button", { name: "Save" }));

    await waitFor(() =>
      expect(client.nameAccount).toHaveBeenCalledWith("acc-2", "Work", ""),
    );
    // The sidebar reads itself again, and calls the account by its new name.
    await waitFor(() => expect(tree.mock.calls.length).toBeGreaterThan(readBefore));
    expect(screen.getByRole("heading", { name: "This account" })).toBeTruthy();
    expect(
      (screen.getByRole("button", { name: "Save" }) as HTMLButtonElement).disabled,
    ).toBe(true);
  });

  it("hangs no hint on the settings button once it can be pressed", async () => {
    // A hint on a working button opened whenever the button took the focus -- and the focus is
    // put back on it by hand when the settings close, so a hint appeared over a screen the person
    // had just left and stayed there, with no pointer anywhere near it to take it away.
    renderApp();

    const gear = await screen.findByRole("button", { name: "Settings" });

    expect(gear.closest("span[data-state]")).toBeNull();
  });
});

describe("App, the side column", () => {
  it("takes Compose out of the column while the settings are in front, and puts it back", async () => {
    // The column lists the parts of the settings while they are open, and a button for writing a
    // message above that list would push it down by a button and a gap for nothing: nobody
    // writes from the settings. The list starts at the top, where Compose stands otherwise.
    overview.mockResolvedValue(ONE_ACCOUNT);
    renderApp();

    // Drawn, and unavailable, while the workspace is still being read: a press then does nothing.
    const compose = await screen.findByRole("button", { name: /^compose$/i });
    await waitFor(() =>
      expect((compose as HTMLButtonElement).disabled).toBe(false),
    );
    fireEvent.click(compose);
    await screen.findByLabelText(/^subject$/i);
    // Only the settings take it away: over a message being written it stays, and pressing it
    // there starts a new one.
    expect(screen.getByRole("button", { name: /^compose$/i })).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    await screen.findByRole("heading", { name: "Settings" });

    expect(screen.queryByRole("button", { name: /^compose$/i })).toBeNull();
    const column = screen.getByRole("separator", {
      name: "Resize Settings",
    }).parentElement!;
    const first = [...column.children].find(
      (child) => !(child as HTMLElement).hidden,
    );
    expect(
      first?.contains(screen.getByRole("navigation", { name: "Settings" })),
      "the parts of the settings are the first thing in the column",
    ).toBe(true);

    fireEvent.click(screen.getByRole("button", { name: "Close this screen" }));

    // Back to the message, and Compose back above the mailboxes.
    await screen.findByLabelText(/^subject$/i);
    expect(screen.getByRole("button", { name: /^compose$/i })).toBeTruthy();
  });

  it("gives the focus back to Compose when the settings were opened from it by key", async () => {
    // A person who tabbed to Compose and pressed the settings key comes back to where they were
    // standing, not to the gear at the other end of the column.
    overview.mockResolvedValue(ONE_ACCOUNT);
    renderApp();

    const compose = await screen.findByRole("button", { name: /^compose$/i });
    await waitFor(() =>
      expect((compose as HTMLButtonElement).disabled).toBe(false),
    );
    compose.focus();

    fireEvent.keyDown(window, { code: "Comma", metaKey: true });
    await screen.findByRole("heading", { name: "Settings" });
    expect(screen.queryByRole("button", { name: /^compose$/i })).toBeNull();

    fireEvent.keyDown(window, { key: "Escape" });

    await waitFor(() =>
      expect(document.activeElement).toBe(
        screen.getByRole("button", { name: /^compose$/i }),
      ),
    );
  });

  it("puts the plus, the settings button and the one that folds the sidebar side by side, beside the activity line", async () => {
    // Rows at the foot of the column -- one saying how things are, the others holding a button
    // each -- would be rows of height taken from the mailboxes. The line takes the width the three
    // buttons leave it, and the foot is one button tall.
    howThings.mockResolvedValue({ ...QUIET, stoppedBy: "offline" });
    renderApp();

    const gear = await screen.findByRole("button", { name: "Settings" });
    const plus = screen.getByRole("button", { name: "Add an account or a group" });
    const fold = screen.getByRole("button", { name: "Collapse the sidebar" });
    const line = (await screen.findByText(/connection failed/i)).closest(
      "[role=status]",
    );

    expect(line, "the activity line is drawn").toBeTruthy();
    // In one row: the plus, the gear, and the fold after it.
    const buttons = gear.parentElement!;
    expect([...buttons.children]).toEqual([plus, gear, fold]);
    expect(buttons.className.split(/\s+/)).not.toContain("flex-col");
    // After the line, so the two stand at the end of its row.
    expect(line!.parentElement).toBe(buttons.parentElement);
    expect(buttons.parentElement!.lastElementChild).toBe(buttons);
    // Along the bottom rather than the middle: a line that wraps grows upward, and the buttons
    // stay where they stood at the column's foot rather than climbing with it.
    const foot = buttons.parentElement!.className.split(/\s+/);
    expect(foot).toContain("items-end");
    expect(foot).not.toContain("items-center");
  });

  it("gives a round a line of its own across the foot, above the line and the buttons", async () => {
    // A round's words are cut short where the room runs out. Beside the gear they ran out with the
    // foot's whole width to spare, up to the edge of the fold.
    howThings.mockResolvedValue({ ...QUIET, stoppedBy: "offline" });
    beingRead.mockResolvedValue({ done: 23, asked: 28, through: 23000, of: 28000 });
    renderApp();

    const bar = await screen.findByRole(
      "progressbar",
      { name: "Mail is being checked" },
    );
    const line = (await screen.findByText(/connection failed/i)).closest(
      "[role=status]",
    )!;
    const round = bar.closest("[role=status]")!;
    const fold = screen.getByRole("button", { name: "Collapse the sidebar" });
    const foot = fold.parentElement!.parentElement!;

    expect(round).not.toBe(line);
    expect(line.contains(bar)).toBe(false);
    // A row of the foot's own, the whole of its width, ahead of the line and the buttons.
    expect(round.parentElement).toBe(foot);
    expect(round.className.split(/\s+/)).toContain("basis-full");
    expect(foot.className.split(/\s+/)).toContain("flex-wrap");
    const order = [...foot.children];
    expect(order.indexOf(round)).toBeLessThan(order.indexOf(line));
  });

  it("puts the line above the buttons where beside them it would be narrower than its words", async () => {
    // Three buttons leave the narrowest column a strip a few pixels wide beside them. The line
    // grows into what they leave, from a basis of six rem and never below its longest word, so
    // where that does not fit beside them the foot wraps it onto a row of its own.
    howThings.mockResolvedValue({ ...QUIET, stoppedBy: "offline" });
    renderApp();

    const line = (await screen.findByText(/connection failed/i)).closest(
      "[role=status]",
    )!;
    const classes = line.className.split(/\s+/);

    expect(classes).toEqual(expect.arrayContaining(["grow", "basis-24"]));
    // No minimum of nothing, which let the buttons press it into a strip of letters, and no row
    // of its own where there is room beside them.
    expect(classes).not.toContain("min-w-0");
    expect(classes).not.toContain("basis-full");
  });

  it("leaves nothing at the foot while the settings are in front and nothing is reported", async () => {
    // The gear goes with the settings in front, there is nothing to fold beside their parts, and the
    // line says nothing when all is well. A foot kept for none of them is a gap under the list.
    renderApp();

    const gear = await screen.findByRole("button", { name: "Settings" });
    const buttons = gear.parentElement!;
    const foot = buttons.parentElement!;
    // Asked, and answered with nothing to say, before anything is counted.
    await waitFor(() => expect(howThings).toHaveBeenCalled());
    expect([...foot.children]).toEqual([buttons]);

    fireEvent.click(gear);
    await screen.findByRole("heading", { name: "Settings" });

    expect(foot.isConnected, "the foot is the same element").toBe(true);
    expect([...foot.children]).toEqual([buttons]);
    expect(screen.queryByRole("button", { name: /the sidebar$/ })).toBeNull();
    expect(
      screen.queryByRole("button", { name: "Add an account or a group" }),
    ).toBeNull();
    // The plus and the fold hidden rather than taken out, so the focus can come back to them.
    expect(
      [...buttons.querySelectorAll("button")].map((button) => button.hidden),
    ).toEqual([true, true]);
  });

  it("gives the focus back to the fold when the settings were opened from it by key", async () => {
    renderApp();

    const fold = await screen.findByRole("button", {
      name: "Collapse the sidebar",
    });
    // The window is out of reach until its settings say nobody is to be greeted.
    await waitFor(() =>
      expect(document.querySelector("[data-onboarding]")).toBeNull(),
    );
    fold.focus();

    fireEvent.keyDown(window, { code: "Comma", metaKey: true });
    await screen.findByRole("heading", { name: "Settings" });
    fireEvent.keyDown(window, { key: "Escape" });

    await waitFor(() => expect(document.activeElement).toBe(fold));
  });

  it("gives the focus back to the plus when the settings were opened from it by key", async () => {
    renderApp();

    const plus = await screen.findByRole("button", {
      name: "Add an account or a group",
    });
    // The window is out of reach until its settings say nobody is to be greeted.
    await waitFor(() =>
      expect(document.querySelector("[data-onboarding]")).toBeNull(),
    );
    plus.focus();

    fireEvent.keyDown(window, { code: "Comma", metaKey: true });
    await screen.findByRole("heading", { name: "Settings" });
    fireEvent.keyDown(window, { key: "Escape" });

    await waitFor(() => expect(document.activeElement).toBe(plus));
  });

  it("shows a group the plus at the foot has added among the mailboxes", async () => {
    renderApp();
    await waitFor(() =>
      expect(document.querySelector("[data-onboarding]")).toBeNull(),
    );

    await openThePlus();
    fireEvent.click(await screen.findByRole("menuitem", { name: "Add group" }));
    const field = await screen.findByRole("textbox", { name: "Group name" });
    groupsRead.mockResolvedValue([
      { id: "g1", name: "Work", place: 0, collapsed: false, sorting: "manual", accounts: [] },
    ]);
    fireEvent.change(field, { target: { value: "Work" } });
    fireEvent.submit(field.closest("form")!);

    const mailboxes = screen.getByRole("navigation", { name: "Mailboxes" });
    expect(await within(mailboxes).findByText("Work")).toBeTruthy();
    expect(makingGroup).toHaveBeenCalledExactlyOnceWith("Work");
  });

  it("keeps the activity line at the foot while the settings are in front", async () => {
    // What is being read does not stop mattering because the settings are open. The gear leaves
    // and the fold has nothing to fold; the line stays.
    howThings.mockResolvedValue({ ...QUIET, stoppedBy: "offline" });
    renderApp();

    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    await screen.findByRole("heading", { name: "Settings" });

    const line = (await screen.findByText(/connection failed/i)).closest(
      "[role=status]",
    )!;
    expect(line.parentElement!.className).toContain("mt-auto");
    expect(screen.queryByRole("button", { name: "Settings" })).toBeNull();
    expect(screen.queryByRole("button", { name: /the sidebar$/ })).toBeNull();
  });

});

describe("App, the sidebar folded into a rail", () => {
  /** The column the sidebar is, found by the mailboxes it lists. */
  function theSidebar(): HTMLElement {
    return screen
      .getByRole("navigation", { name: "Mailboxes" })
      .closest("section")!;
  }

  /** Compose, once there is something to write from. */
  async function composeIsReady(name: string | RegExp) {
    const compose = await screen.findByRole("button", { name });
    await waitFor(() =>
      expect((compose as HTMLButtonElement).disabled).toBe(false),
    );
    return compose;
  }

  it("opens on a first start", async () => {
    overview.mockResolvedValue(ONE_ACCOUNT);
    renderApp();

    await waitFor(() => expect(keptFolded).toHaveBeenCalled());
    const compose = await composeIsReady(/^compose$/i);

    // Compose in words, the heading over the mailboxes, and the plus that adds one, or a group, at
    // the foot before the gear rather than in the heading.
    expect(compose.querySelector("svg")).toBeNull();
    const plus = screen.getByRole("button", { name: "Add an account or a group" });
    expect(screen.getByText("Mailboxes").parentElement!.contains(plus)).toBe(false);
    expect(plus.nextElementSibling).toBe(
      screen.getByRole("button", { name: "Settings" }),
    );
    expect(screen.getByRole("separator", { name: "Resize Mailboxes" })).toBeTruthy();
  });

  it("folds into a rail by the button under the gear, and keeps it that way", async () => {
    overview.mockResolvedValue(ONE_ACCOUNT);
    renderApp();
    await composeIsReady(/^compose$/i);

    fireEvent.click(screen.getByRole("button", { name: "Collapse the sidebar" }));

    expect(keepingFolded).toHaveBeenCalledExactlyOnceWith(true);
    const rail = theSidebar();
    expect(rail.style.width).toBe("72px");
    // The plus over the gear, and the button that opens it again under the gear: the rail has no
    // width for a row of them.
    const plus = within(rail).getByRole("button", { name: "Add an account or a group" });
    const gear = within(rail).getByRole("button", { name: "Settings" });
    const unfold = within(rail).getByRole("button", { name: "Expand the sidebar" });
    expect([...gear.parentElement!.children]).toEqual([plus, gear, unfold]);
    expect(gear.parentElement!.className.split(/\s+/)).toContain("flex-col");
    // An edge that cannot be dragged has no handle to drag it by.
    expect(screen.queryByRole("separator", { name: "Resize Mailboxes" })).toBeNull();

    // Compose is an icon, and the button that gets mail stands under it.
    const buttons = within(rail).getAllByRole("button");
    const compose = within(rail).getByRole("button", { name: "Compose" });
    expect(compose.querySelector("svg.lucide-square-pen")).toBeTruthy();
    const getMail = within(rail).getByRole("button", { name: "Get new mail" });
    expect(buttons.indexOf(getMail)).toBe(buttons.indexOf(compose) + 1);

    // The heading in words goes.
    expect(screen.queryByText("Mailboxes")).toBeNull();

    // The mailboxes are icons.
    expect(
      within(rail)
        .getByRole("button", { name: /^Inbox/ })
        .querySelector("svg.lucide-inbox"),
    ).toBeTruthy();
  });

  it("opens again by the same button, at the width it was dragged to", async () => {
    paneWidths.mockResolvedValue({ sidebar: 300, list: null });
    keptFolded.mockResolvedValue(true);
    renderApp();

    const unfold = await screen.findByRole("button", {
      name: "Expand the sidebar",
    });
    unfold.focus();
    fireEvent.click(unfold);

    expect(keepingFolded).toHaveBeenCalledExactlyOnceWith(false);
    await waitFor(() => expect(theSidebar().style.width).toBe("300px"));
    expect(screen.getByRole("separator", { name: "Resize Mailboxes" })).toBeTruthy();
    // The same button, named for what it does now, and still where the keyboard left the focus.
    const fold = screen.getByRole("button", { name: "Collapse the sidebar" });
    expect(fold).toBe(unfold);
    expect(document.activeElement).toBe(fold);
  });

  it("draws a sidebar left folded folded from the first frame, before the core answers", () => {
    // The core says it in the address the window opens at, read before it made the window.
    window.history.replaceState(null, "", "/index.html?sidebar=folded");
    keptFolded.mockReturnValue(new Promise<boolean>(() => {}));
    try {
      renderApp();

      expect(
        screen.getByRole("button", { name: "Expand the sidebar" }),
      ).toBeTruthy();
      expect(theSidebar().style.width).toBe("72px");
      expect(theSidebar().className).not.toContain("transition-[width]");
    } finally {
      window.history.replaceState(null, "", "/");
    }
  });

  it("follows what is kept in a window started again since its address was written", async () => {
    // A window started again keeps the address it was made with, which can be older than the fold.
    window.history.replaceState(null, "", "/index.html?sidebar=folded");
    keptFolded.mockResolvedValue(false);
    try {
      renderApp();

      expect(
        await screen.findByRole("button", { name: "Collapse the sidebar" }),
      ).toBeTruthy();
    } finally {
      window.history.replaceState(null, "", "/");
    }
  });

  it("opens folded where it was left folded, without moving", async () => {
    // What was kept arrives after the first draw. Moving to it would be the window folding its
    // own sidebar while the person watches, every time it starts.
    keptFolded.mockResolvedValue(true);
    renderApp();

    await screen.findByRole("button", { name: "Expand the sidebar" });
    const rail = theSidebar();

    expect(rail.style.width).toBe("72px");
    expect(rail.className).not.toContain("transition-[width]");
    expect(rail.style.transitionDuration).toBe("");
    expect((rail.firstElementChild as HTMLElement).style.width).toBe("");
  });

  it("moves the edge for the person who folds it, and stops once it is there", async () => {
    renderApp();

    fireEvent.click(
      await screen.findByRole("button", { name: "Collapse the sidebar" }),
    );
    const rail = theSidebar();
    const inside = rail.firstElementChild as HTMLElement;

    // On its way, and what is inside is cut off at the edge rather than spilling over the list,
    // laid out at the width it is going to.
    expect(rail.className).toContain("transition-[width]");
    expect(rail.className).toContain("overflow-hidden");
    expect(rail.style.transitionDuration).toBe("200ms");
    expect(inside.style.width).toBe("72px");

    await waitFor(() =>
      expect(rail.className).not.toContain("transition-[width]"),
    );
    expect(rail.className).not.toContain("overflow-hidden");
    expect(inside.style.width).toBe("");

    // And the same way back, to the width it opens at.
    fireEvent.click(screen.getByRole("button", { name: "Expand the sidebar" }));
    expect(rail.className).toContain("transition-[width]");
    expect(inside.style.width).toBe("240px");
    await waitFor(() =>
      expect(rail.className).not.toContain("transition-[width]"),
    );
  });

  it("keeps a press made before what was kept arrived", async () => {
    let answer: (folded: boolean) => void = () => {};
    keptFolded.mockReturnValue(
      new Promise<boolean>((resolve) => {
        answer = resolve;
      }),
    );
    renderApp();

    fireEvent.click(
      await screen.findByRole("button", { name: "Collapse the sidebar" }),
    );
    await act(async () => answer(false));

    expect(screen.getByRole("button", { name: "Expand the sidebar" })).toBeTruthy();
    expect(theSidebar().style.width).toBe("72px");
  });

  it("stays folded for the session when it could not be kept", async () => {
    // As a width that could not be kept does: what is on screen is what the person asked for,
    // and a red panel over a sidebar is a large answer to a small thing.
    keepingFolded.mockRejectedValue(new Error("the profile is busy"));
    renderApp();

    fireEvent.click(
      await screen.findByRole("button", { name: "Collapse the sidebar" }),
    );
    await waitFor(() => expect(keepingFolded).toHaveBeenCalled());

    expect(screen.getByRole("button", { name: "Expand the sidebar" })).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("names every icon in a hint", async () => {
    overview.mockResolvedValue(ONE_ACCOUNT);
    keptFolded.mockResolvedValue(true);
    renderApp();
    // Folded first: the column is drawn open until what was kept arrives.
    await screen.findByRole("button", { name: "Expand the sidebar" });
    await composeIsReady("Compose");
    const rail = theSidebar();

    for (const name of [
      "Compose",
      "Get new mail",
      "Inbox",
      "Expand the sidebar",
    ]) {
      const button = within(rail).getByRole("button", {
        name: new RegExp(`^${name}`),
      });
      act(() => button.focus());
      expect((await screen.findByRole("tooltip")).textContent).toContain(name);
      act(() => button.blur());
      await waitFor(() => expect(screen.queryByRole("tooltip")).toBeNull());
    }
  });

  it("names the gear in a hint under the pointer, and not when the focus is handed back to it", async () => {
    keptFolded.mockResolvedValue(true);
    renderApp();
    const gear = await screen.findByRole("button", { name: "Settings" });

    fireEvent.pointerEnter(gear);
    expect((await screen.findByRole("tooltip")).textContent).toBe("Settings");
    fireEvent.pointerLeave(gear);
    await waitFor(() => expect(screen.queryByRole("tooltip")).toBeNull());

    // Opened and closed, the settings give the focus back to the gear, which nobody is pointing at.
    fireEvent.click(gear);
    await screen.findByRole("heading", { name: "Settings" });
    fireEvent.click(screen.getByRole("button", { name: "Close this screen" }));
    await waitFor(() =>
      expect(document.activeElement).toBe(
        screen.getByRole("button", { name: "Settings" }),
      ),
    );
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("opens the column beside the settings with their parts whole, and folds it again when they close", async () => {
    // The parts of the settings are a list of words, and the rail has no room for one: beside the
    // settings the column is open whatever was kept, with nothing to fold, and what was kept is
    // left as it was.
    overview.mockResolvedValue(ONE_ACCOUNT);
    keptFolded.mockResolvedValue(true);
    renderApp();
    await screen.findByRole("button", { name: "Expand the sidebar" });
    await composeIsReady("Compose");
    const column = theSidebar();
    expect(column.style.width).toBe("72px");

    fireEvent.click(screen.getByRole("button", { name: "Settings" }));
    await screen.findByRole("heading", { name: "Settings" });

    expect(column.style.width).toBe("240px");
    expect(
      within(column).getByRole("navigation", { name: "Settings" }),
    ).toBeTruthy();
    expect(screen.queryByRole("button", { name: /the sidebar$/ })).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Close this screen" }));

    expect(
      await screen.findByRole("button", { name: "Expand the sidebar" }),
    ).toBeTruthy();
    expect(column.style.width).toBe("72px");
    expect(keepingFolded).not.toHaveBeenCalled();
  });

  it("opens the sidebar from a mark that stands for what the foot would say", async () => {
    howThings.mockResolvedValue({ ...QUIET, stoppedBy: "offline" });
    keptFolded.mockResolvedValue(true);
    renderApp();

    const mark = await screen.findByRole("button", {
      name: /connection failed/i,
    });
    fireEvent.click(mark);

    expect(keepingFolded).toHaveBeenCalledExactlyOnceWith(false);
    expect(
      (await screen.findByText(/connection failed/i)).closest("p"),
      "said in words in the open foot",
    ).toBeTruthy();
  });
});

describe("App, a key the system store would not hand over", () => {
  // Said differently by system, because the way back differs: the keychain and Credential Manager
  // are always there, and a Linux keyring may not be running at all.
  const refused = {
    code: "storageKeyUnavailable",
    message: "The key this device keeps its mail under could not be read.",
    path: "/somewhere/profile.sqlite3",
  };

  it("offers no plus while its screen is up, where no account could be added", async () => {
    runningOn(MAC);
    overview.mockRejectedValue(refused);
    preferences.mockRejectedValue(refused);
    tree.mockRejectedValue(refused);

    renderApp();
    await screen.findByRole("alert");

    expect(
      screen.queryByRole("button", { name: "Add an account or a group" }),
    ).toBeNull();
    // Kept, hidden, as the rest of what the foot holds back is.
    const kept = screen.getByLabelText("Add an account or a group", {
      selector: "button",
    });
    expect((kept as HTMLButtonElement).hidden).toBe(true);
  });

  it("reads everything again when the key arrives after the window came up without it", async () => {
    // The keychain asks a person before it hands the key to a new build, and they can answer after
    // the start stopped waiting. The core opens the databases with the key that came and says so;
    // a window that went on showing this screen would be telling somebody who had just allowed it
    // that the key could not be had.
    runningOn(MAC);
    overview.mockRejectedValue(refused);
    preferences.mockRejectedValue(refused);
    tree.mockRejectedValue(refused);
    let arrived: (() => void) | undefined;
    keyArrived.mockImplementation(async (handler) => {
      arrived = handler;
      return () => {};
    });
    startingAgain.mockClear();

    renderApp();
    await screen.findByRole("alert");
    expect(startingAgain).not.toHaveBeenCalled();

    expect(arrived).toBeDefined();
    arrived?.();

    expect(startingAgain).toHaveBeenCalledTimes(1);
  });

  it.each([
    ["a Mac", MAC],
    ["Windows", WINDOWS],
  ])(
    "does not offer to set the files aside when a store that is always there refused the key, on %s",
    async (_, agent) => {
      // Two failures reach this screen and only one of them is a file. When the system store will
      // not hand over the key, the files are whole and the key is where it has always been —
      // setting them aside repairs nothing and costs the account settings and everything unsent.
      // Offering it there is offering somebody a way to lose what they wrote for nothing.
      runningOn(agent);
      overview.mockRejectedValue(refused);
      preferences.mockRejectedValue(refused);
      tree.mockRejectedValue(refused);

      renderApp();

      const recovery = await screen.findByRole("alert");
      // What is said instead is something a person can act on — said once the screen has its own
      // answer about the store, so it is said about the store this device has.
      expect(
        await within(recovery).findByText(
          /Allow access when your system asks, and the app opens by itself\. If access was refused, quit the app and open it again$/,
        ),
      ).toBeTruthy();
      // Said once, by that sentence, about the files the path names.
      expect(within(recovery).queryByText(/could not be read/i)).toBeNull();
      expect(within(recovery).getByText(/profile\.sqlite3/)).toBeTruthy();

      // The button, and the sentence under it that explains what it costs.
      expect(
        within(recovery).queryByRole("button", { name: /start fresh/i }),
      ).toBeNull();
      expect(within(recovery).queryByText(/are not carried over/i)).toBeNull();

      // A device with a store of its own has no master password to offer.
      expect(
        within(recovery).queryByRole("button", { name: /^unlock$/i }),
      ).toBeNull();
    },
  );

  it("says to start the keyring the key is in, and leaves a way out if it is gone", async () => {
    // Databases written under a key a Linux keyring holds go on asking that keyring, and a file is
    // never made over them. It may not be running, or be locked — or be gone for good, and a screen
    // that only says to start it is one nobody leaves then.
    runningOn(LINUX);
    overview.mockRejectedValue(refused);
    preferences.mockRejectedValue(refused);
    tree.mockRejectedValue(refused);

    renderApp();

    const recovery = await screen.findByRole("alert");
    expect(
      await within(recovery).findByText(/start or unlock the system keyring/i),
    ).toBeTruthy();
    expect(within(recovery).queryByText(/allow access/i)).toBeNull();
    expect(within(recovery).queryByText(/could not be read/i)).toBeNull();
    expect(within(recovery).getByText(/profile\.sqlite3/)).toBeTruthy();
    expect(
      within(recovery).getByRole("button", { name: /start fresh/i }),
    ).toBeTruthy();
    // What comes after the press, said before it: not that the passwords stay in a keyring that may
    // be gone, but what the next start does if it still does not answer.
    expect(
      within(recovery).getByText(/asks for a master password/i),
    ).toBeTruthy();
    expect(within(recovery).queryByText(/your passwords stay in/i)).toBeNull();
    // Never a master password: a file chosen now would hold everything but that key.
    expect(
      within(recovery).queryByRole("button", {
        name: /^unlock$|set password/i,
      }),
    ).toBeNull();
  });

  it("says nothing about the key until it knows which store this device has", async () => {
    // Every sentence here is about a store, and naming the wrong one is worse than naming none:
    // somebody whose secrets are in a file would be sent to start a keyring.
    runningOn(LINUX);
    let answer: (state: "system") => void = () => {};
    secretStore.mockReturnValue(
      new Promise((resolve) => {
        answer = resolve;
      }),
    );
    overview.mockRejectedValue(refused);
    preferences.mockRejectedValue(refused);
    tree.mockRejectedValue(refused);

    renderApp();

    const recovery = await screen.findByRole("alert");
    expect(within(recovery).queryByText(/start or unlock the system keyring/i)).toBeNull();
    expect(within(recovery).queryByText(/could not be read/i)).toBeNull();
    expect(within(recovery).queryByText(/profile\.sqlite3/)).toBeNull();
    expect(within(recovery).queryByRole("button")).toBeNull();

    await act(async () => {
      answer("system");
    });

    expect(
      await within(recovery).findByText(/start or unlock the system keyring/i),
    ).toBeTruthy();
  });
});

describe("the application menu's settings item", () => {
  it("opens the settings when the menu asks, as the key does", async () => {
    renderApp();
    await screen.findByRole("button", { name: "Settings" });
    await waitFor(() => expect(menuOpens).toHaveBeenCalled());
    const chosen = menuOpens.mock.calls[menuOpens.mock.calls.length - 1][0];

    act(() => chosen());

    expect(
      await screen.findByRole("heading", { name: "Settings" }),
    ).toBeTruthy();
  });

  it("stops listening to the menu once the window has gone", async () => {
    const stop = vi.fn();
    menuOpens.mockResolvedValue(stop);
    const { unmount } = render(
      <I18nProvider initial="en">
        <App />
      </I18nProvider>,
    );
    await waitFor(() => expect(menuOpens).toHaveBeenCalled());
    await act(async () => {});

    unmount();

    expect(stop).toHaveBeenCalled();
  });

  it("stops listening for the menu's Undo once the window has gone", async () => {
    const stop = vi.fn();
    menuUndoes.mockResolvedValue(stop);
    const { unmount } = render(
      <I18nProvider initial="en">
        <App />
      </I18nProvider>,
    );
    await waitFor(() => expect(menuUndoes).toHaveBeenCalled());
    await act(async () => {});

    unmount();

    expect(stop).toHaveBeenCalled();
  });

  it("stops listening for the menu's Undo that was still being set up when the window went", async () => {
    const stop = vi.fn();
    let listening: (stop: () => void) => void = () => {};
    menuUndoes.mockImplementation(
      () => new Promise<() => void>((resolve) => (listening = resolve)),
    );
    const { unmount } = render(
      <I18nProvider initial="en">
        <App />
      </I18nProvider>,
    );
    await waitFor(() => expect(menuUndoes).toHaveBeenCalled());

    unmount();
    await act(async () => listening(stop));

    expect(stop).toHaveBeenCalled();
  });
});

describe("App, the onboarding", () => {
  /** A profile that has never been through it: what the window greets. */
  async function firstStart() {
    const stored = await preferences();
    preferences.mockResolvedValue({ ...stored, welcomed: false });
  }

  it("greets nobody who has finished it", async () => {
    renderApp();

    expect(
      await screen.findByRole("button", { name: "Settings" }),
    ).toBeTruthy();
    expect(document.querySelector("[data-onboarding]")).toBeNull();
    expect(document.querySelector("main")?.hasAttribute("inert")).toBe(false);
  });

  it("greets a person at the start, over a window it puts out of reach", async () => {
    await firstStart();
    renderApp();

    expect(
      await screen.findByRole("dialog", { name: "Welcome to Lyonoyl\u00a0Mail" }),
    ).toBeTruthy();
    expect(document.querySelector("main")?.hasAttribute("inert")).toBe(true);
  });

  it("leaves the window's keys alone while it is up", async () => {
    // The settings opening behind it would be the window doing something nobody can see.
    await firstStart();
    renderApp();
    await screen.findByRole("dialog", { name: "Welcome to Lyonoyl\u00a0Mail" });

    fireEvent.keyDown(window, { code: "Comma", metaKey: true });

    expect(screen.queryByRole("heading", { name: "Settings" })).toBeNull();
  });

  it("hides the window from the first frame, while the settings are still being read", async () => {
    // Drawn only once they arrived, it would show the window for the moment before.
    await firstStart();
    preferences.mockReturnValue(new Promise(() => {}));
    renderApp();

    expect(document.querySelector("[data-onboarding]")).not.toBeNull();
    expect(document.querySelector("main")?.hasAttribute("inert")).toBe(true);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("gives the window back once it is finished, its keys with it", async () => {
    await firstStart();
    vi.mocked(client.setLookForUpdates).mockImplementation(async (look) => ({
      ...(await preferences()),
      lookForUpdates: look,
    }));
    vi.mocked(client.setWelcomed).mockImplementation(async (welcomed) => ({
      ...(await preferences()),
      lookForUpdates: "onceADay",
      welcomed,
    }));
    renderApp();
    await screen.findByRole("dialog", { name: "Welcome to Lyonoyl\u00a0Mail" });
    for (const _ of [1, 2, 3, 4]) {
      fireEvent.click(screen.getByRole("button", { name: "Next" }));
    }
    fireEvent.click(screen.getByRole("button", { name: "Finish" }));

    // Gone once it has faded, and not before: the window is under it until then.
    await waitFor(() =>
      expect(document.querySelector("[data-onboarding]")).toBeNull(),
    );
    expect(document.querySelector("main")?.hasAttribute("inert")).toBe(false);
    // The window listens again a moment after the fading ends, which is outside any press: the key
    // is pressed until it answers, rather than once at an instant that may come before it.
    await waitFor(() => {
      fireEvent.keyDown(window, { code: "Comma", metaKey: true });
      expect(screen.getByRole("heading", { name: "Settings" })).toBeTruthy();
    });
  });

  it("puts the colours chosen on it on the window at once, while it is still up", async () => {
    await firstStart();
    const stored = await preferences();
    vi.mocked(client.setTheme).mockImplementation(async (theme) => ({
      ...stored,
      theme,
    }));
    renderApp();
    await screen.findByRole("dialog", { name: "Welcome to Lyonoyl\u00a0Mail" });
    fireEvent.click(screen.getByRole("button", { name: "Next" }));
    expect(document.documentElement.classList.contains("dark")).toBe(false);

    fireEvent.click(screen.getByRole("button", { name: "Dark" }));

    await waitFor(() =>
      expect(document.documentElement.classList.contains("dark")).toBe(true),
    );
    expect(client.setTheme).toHaveBeenCalledWith("dark");
    // Worn and kept, and nothing finished: the greeting is still up, on the same step.
    expect(screen.getByRole("dialog", { name: "Appearance" })).toBeTruthy();
  });

  it("does not greet a window that could not open its mail", async () => {
    // The trouble a failed start explains comes first; a welcome over it would hide it.
    await firstStart();
    overview.mockRejectedValue(new Error("the files would not open"));
    renderApp();

    await waitFor(() => expect(overview).toHaveBeenCalled());
    await act(async () => {});
    expect(
      screen.queryByRole("dialog", { name: "Welcome to Lyonoyl\u00a0Mail" }),
    ).toBeNull();
  });
});

describe("leaving a screen by key", () => {
  it("opens the settings on the key every application on the desk uses", async () => {
    renderApp();
    await screen.findByRole("button", { name: "Settings" });

    fireEvent.keyDown(window, { code: "Comma", metaKey: true });

    expect(
      await screen.findByRole("heading", { name: "Settings" }),
    ).toBeTruthy();
  });

  it("leaves the settings on Escape", async () => {
    // The shortcut list has promised this since before anything answered it.
    renderApp();
    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    await screen.findByRole("heading", { name: "Settings" });

    fireEvent.keyDown(window, { key: "Escape" });

    await waitFor(() =>
      expect(screen.queryByRole("heading", { name: "Settings" })).toBeNull(),
    );
  });

  it("does not leave while an input method is composing", async () => {
    // Escape is how a half-typed string is cancelled, and there it belongs to the keyboard rather
    // than to this window. It is the one shortcut here that answers while a field has the focus,
    // so nothing else protects it.
    renderApp();
    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    await screen.findByRole("heading", { name: "Settings" });

    fireEvent.keyDown(window, { key: "Escape", isComposing: true });
    fireEvent.keyDown(window, { key: "Escape", keyCode: 229 });

    await new Promise((settle) => setTimeout(settle, 40));
    expect(screen.getByRole("heading", { name: "Settings" })).toBeTruthy();
  });

  it("leaves nothing when no screen is open", async () => {
    // Escape with the list in front is a key that has nothing to do, and must not throw.
    renderApp();
    await screen.findByRole("button", { name: "Settings" });

    fireEvent.keyDown(window, { key: "Escape" });

    expect(screen.getByRole("button", { name: "Settings" })).toBeTruthy();
  });
});

describe("App, focus when a screen replaces the pane", () => {
  it("moves the focus into the screen that just opened", async () => {
    // Swapping the pane left focus on a button that no longer exists, so it fell to the body: the
    // new screen was never announced, and Tab started again from the top of the window instead of
    // continuing inside what had just opened.
    renderApp();

    const gear = await screen.findByRole("button", { name: /settings/i });
    fireEvent.click(gear);

    await waitFor(() => {
      const focused = document.activeElement;
      expect(focused?.tagName).toBe("SECTION");
    });
  });

  it("gives the focus back to where it came from when the screen closes", async () => {
    renderApp();

    const gear = await screen.findByRole("button", { name: /settings/i });
    // Pressed, which in a browser also focuses it. The test says so out loud because the DOM used
    // here does not do it, and the thing under test is where the focus goes back to.
    gear.focus();
    fireEvent.click(gear);
    await waitFor(() =>
      expect(document.activeElement?.tagName).toBe("SECTION"),
    );

    fireEvent.click(screen.getByRole("button", { name: "Close this screen" }));

    // Back to the control that opened it, rather than to the top of the window. Asked for by
    // name rather than held on to: the gear leaves the page while the settings are on it, so the
    // one that comes back is the same control and a different element.
    await waitFor(() =>
      expect(document.activeElement).toBe(
        screen.getByRole("button", { name: /settings/i }),
      ),
    );
  });
});

describe("App, the keys the window answers to", () => {
  it("opens the list of keys, and closes it on Escape", async () => {
    // A shortcut nobody knows about is a shortcut that does not exist.
    renderApp();
    await screen.findByRole("button", { name: /settings/i });

    fireEvent.keyDown(window, { key: "?" });

    const panel = await screen.findByRole("dialog");
    expect(panel.textContent).toMatch(/write a message/i);
    expect(panel.textContent).toMatch(/forward the message being read/i);
    expect(panel.textContent).toMatch(/reply to everybody on the message being read/i);
    // Each with its letter and its chord, as this system writes a chord.
    expect(panel.textContent).toContain("c \u00b7 Ctrl+N");
    expect(panel.textContent).toContain("a \u00b7 Ctrl+Shift+R");
    expect(panel.textContent).toContain("Delete \u00b7 Ctrl+Delete");

    fireEvent.keyDown(panel, { key: "Escape", bubbles: true });
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("holds every other key while the list of keys is open, and the window behind it out of reach", async () => {
    // The list says it is the only thing on the screen. A key acting behind it would be the window
    // doing something nobody can see under the dimmed list.
    renderApp();
    await screen.findByRole("button", { name: /settings/i });
    fireEvent.keyDown(window, { key: "?" });
    const panel = await screen.findByRole("dialog");

    fireEvent.keyDown(panel, { key: "c", bubbles: true });
    fireEvent.keyDown(panel, {
      key: ",",
      code: "Comma",
      metaKey: true,
      bubbles: true,
    });

    expect(screen.queryByLabelText(/^subject$/i)).toBeNull();
    expect(document.querySelector("[data-settings-body]")).toBeNull();
    expect(screen.getAllByRole("dialog")).toEqual([panel]);
    expect(document.querySelector("main")?.hasAttribute("inert")).toBe(true);

    // Closed, the window is reached and listens again.
    fireEvent.keyDown(panel, { key: "Escape", bubbles: true });
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(document.querySelector("main")?.hasAttribute("inert")).toBe(false);
    fireEvent.keyDown(window, { key: "?" });
    expect(await screen.findByRole("dialog")).toBeTruthy();
  });

  it("opens the list of keys by the question mark of an Arabic keyboard", async () => {
    renderApp();
    await screen.findByRole("button", { name: /settings/i });

    fireEvent.keyDown(window, { key: "؟", code: "Slash", shiftKey: true });

    expect(await screen.findByRole("dialog")).toBeTruthy();
  });

  it("does not act on a letter typed into a field", async () => {
    // `c` in a subject line must not throw away the message being written and open another.
    renderApp();
    await screen.findByRole("button", { name: /settings/i });

    const field = document.createElement("input");
    document.body.appendChild(field);
    field.focus();
    fireEvent.keyDown(field, { key: "?", bubbles: true });

    expect(screen.queryByRole("dialog")).toBeNull();
    field.remove();
  });

  it("does not act on a letter held with a system key", async () => {
    renderApp();
    await screen.findByRole("button", { name: /settings/i });

    fireEvent.keyDown(window, { key: "?", metaKey: true });

    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

describe("App, the keys a list or a question keeps to itself", () => {
  it("does not open a message when a letter is typed at a dropdown in the settings", async () => {
    // Typing the first letters of an entry is how a long list is got through. The window answers
    // `c` by opening a message, and the same letter doing both would put one over the settings.
    overview.mockResolvedValue(ONE_ACCOUNT);
    renderApp();

    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    const language = await screen.findByRole("combobox", {
      name: "Interface language",
    });
    language.focus();
    for (const key of ["c", "r", "?"]) fireEvent.keyDown(language, { key });

    expect(screen.queryByLabelText(/^subject$/i)).toBeNull();
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("heading", { name: "Settings" })).toBeTruthy();
  });

  it("does not act behind the question asked before an account is removed", async () => {
    overview.mockResolvedValue(ONE_ACCOUNT);
    vi.mocked(client.getAccountSettings).mockResolvedValue(USER_SETTINGS);
    renderApp();

    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    fireEvent.click(await screen.findByRole("button", { name: "Edit User" }));
    fireEvent.click(
      await screen.findByRole("button", { name: "Remove this account" }),
    );
    const question = await screen.findByRole("alertdialog");
    const keep = within(question).getByRole("button", { name: "Keep it" });
    keep.focus();

    fireEvent.keyDown(keep, { key: "c" });
    fireEvent.keyDown(keep, { key: "?" });
    fireEvent.keyDown(keep, { key: ",", code: "Comma", metaKey: true });

    // Nothing opened behind it: no message, no list of keys, no settings.
    expect(screen.queryByLabelText(/^subject$/i)).toBeNull();
    expect(document.querySelector("[data-settings-body]")).toBeNull();
    expect(screen.getByRole("alertdialog")).toBe(question);
  });

  it("gives each account a form of its own, so nothing typed for one reaches another", async () => {
    // The account screen stays open while the settings turn it to another account. One form for
    // both carried the password typed for the first into the second's fields.
    overview.mockResolvedValue({
      ...ONE_ACCOUNT,
      accounts: [
        ...ONE_ACCOUNT.accounts,
        {
          id: "acc-2",
          email: "zeta@example.com",
          displayName: "Zeta Quorin",
          signsIn: "password" as const,
          canSend: true,
        },
      ],
    });
    vi.mocked(client.getAccountSettings).mockImplementation(async (id) =>
      id === "acc-2"
        ? {
            ...USER_SETTINGS,
            email: "zeta@example.com",
            displayName: "Zeta Quorin",
            senderName: "",
            imapUsername: "zeta@example.com",
          }
        : USER_SETTINGS,
    );
    renderApp();

    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    fireEvent.click(await screen.findByRole("button", { name: "Edit User" }));
    const email = () =>
      document.getElementById("account-email") as HTMLInputElement | null;
    const password = () =>
      document.getElementById("account-password") as HTMLInputElement;
    await waitFor(() => expect(email()?.value).toBe("user@example.com"));
    fireEvent.change(password(), { target: { value: "typed for the first" } });

    fireEvent.keyDown(window, { key: ",", code: "Comma", metaKey: true });
    fireEvent.click(
      await screen.findByRole("button", { name: "Edit Zeta Quorin" }),
    );

    await waitFor(() => expect(email()?.value).toBe("zeta@example.com"));
    expect(password().value).toBe("");
    // And the removal it offers is of this account, by this account's address.
    fireEvent.click(
      await screen.findByRole("button", { name: "Remove this account" }),
    );
    expect(
      await screen.findByRole("alertdialog", {
        name: "Remove zeta@example.com?",
      }),
    ).toBeTruthy();
  });
});

describe("App, before anybody has connected a mailbox", () => {
  it("shows the one thing there is to do, and none of the controls that answer nothing", async () => {
    // A search box over nothing to search, a reading pane beside nothing to read and a compose
    // button on an account that does not exist are three controls that do nothing — and a first
    // screen made mostly of those reads as an application that is already broken.
    overview.mockResolvedValue({
      accounts: [],
      isLocalFirst: true,
    });
    tree.mockResolvedValue(sidebar([]));

    renderApp();

    expect(await screen.findByText(/connect your first mailbox/i)).toBeTruthy();

    expect(screen.queryByPlaceholderText(/search/i)).toBeNull();
    expect(screen.queryByRole("button", { name: /^compose$/i })).toBeNull();
    // Named as the catalogue names it. "Refresh" appears nowhere: the button says "Get new mail",
    // and a check for the word in the code rather than the word on screen matches nothing.
    expect(screen.queryByRole("button", { name: "Get new mail" })).toBeNull();
    expect(screen.queryByText(/select a message to read it/i)).toBeNull();
  });

  it("tells a device whose secrets are in a file that a password goes to that file", async () => {
    // The first thing anybody does after choosing a master password is add a mailbox, and the
    // screen for it says where the password goes. Naming the system's store there is the confusion
    // the master password exists to prevent.
    secretStore.mockResolvedValue("unlocked");
    overview.mockResolvedValue({
      accounts: [],
      isLocalFirst: true,
    });
    tree.mockResolvedValue(sidebar([]));

    renderApp();

    fireEvent.click(
      await screen.findByRole("button", { name: "Connect an email account" }),
    );

    expect(
      await screen.findByText(/kept in the file your master password opens/i),
    ).toBeTruthy();
  });

  it("brings them all back once there is a mailbox", async () => {
    // The other half, and the one that matters: hiding a control is only right while it answers
    // nothing, and a check on the empty state alone would pass on a build that hid them for ever.
    overview.mockResolvedValue({
      accounts: [
        {
          id: "acc-1",
          email: "user@example.com",
          displayName: "User",
          signsIn: "password" as const,
          canSend: true,
        },
      ],
      isLocalFirst: true,
    });

    renderApp();

    expect(
      await screen.findByRole("button", { name: /^compose$/i }),
    ).toBeTruthy();
    expect(screen.getByPlaceholderText(/search/i)).toBeTruthy();
    expect(
      await screen.findByRole("button", { name: "Get new mail" }),
    ).toBeTruthy();
  });
});

describe("App, the folder for sent mail", () => {
  const SENT = {
    folderId: "9",
    name: "Sent",
    role: "sent" as const,
    total: 1,
    unread: 0,
    draftsHere: 0,
    canReceive: false,
    canBeChanged: false,
  };

  /** Sent from here a moment ago, and not taken by a server yet. */
  const FROM_HERE = {
    id: 4,
    sender: "user@example.com",
    senderName: null,
    to: ["kappa@example.net"],
    cc: [],
    bcc: ["sigma@example.org"],
    subject: "About Tuesday",
    body: "Shall we meet at noon?",
    preview: "Shall we meet at noon?",
    files: [],
    writtenAt: 1_700_000_000,
    onItsWay: true,
    sentAs: "<about-tuesday@example.com>",
  };

  /** An account whose folder for sent mail holds one message, with one more sent from here. */
  function withSentMail() {
    overview.mockResolvedValue(ONE_ACCOUNT);
    tree.mockResolvedValue(sidebar([{ ...ACCOUNT, folders: [INBOX, SENT] }]));
    sentFromHere.mockResolvedValue([FROM_HERE]);
    window_.mockImplementation(async (request) =>
      request.scope.kind === "folder" && request.scope.folderId === "9"
        ? {
            rows: [
              {
                inConversation: 1,
                conversationId: null,
                messageId: "30",
                folderId: "9",
                stopped: null,
                subject: "Last week",
                sender: "user@example.com",
                preview: null,
                receivedAt: 1_699_000_000,
                unread: false,
                flagged: false,
                othersFlagged: false,
                leaving: false,
                arriving: false,
              },
            ],
            total: 1,
            viewEpoch: "1",
            notAnswering: [],
          }
        : { rows: [], total: 0, viewEpoch: "1", notAnswering: [] },
    );
    renderApp();
  }

  it("shows a message sent from here above what the server's folder holds", async () => {
    withSentMail();

    fireEvent.click(await screen.findByRole("button", { name: /^sent/i }));

    expect(await screen.findByText("About Tuesday")).toBeTruthy();
    expect(sentFromHere).toHaveBeenCalledWith("acc-1");
    // And the server's part under it: the list this window draws for any folder.
    await waitFor(() =>
      expect(window_).toHaveBeenCalledWith(
        expect.objectContaining({ scope: { kind: "folder", folderId: "9" } }),
      ),
    );
    expect(await screen.findByRole("listbox")).toBeTruthy();
    expect(screen.queryByText("This folder is empty")).toBeNull();
  });

  it("asks nothing about what was sent from here in any other folder", async () => {
    withSentMail();

    await screen.findByRole("button", { name: /^sent/i });
    fireEvent.click(await screen.findByRole("button", { name: /^inbox/i }));
    await waitFor(() =>
      expect(window_).toHaveBeenCalledWith(
        expect.objectContaining({ scope: { kind: "folder", folderId: "1" } }),
      ),
    );

    expect(sentFromHere).not.toHaveBeenCalled();
  });

  it("opens a message sent from here in the reader, and one from the list after it", async () => {
    withSentMail();
    fireEvent.click(await screen.findByRole("button", { name: /^sent/i }));

    fireEvent.click(await screen.findByText("About Tuesday"));

    const article = await screen.findByRole("article");
    expect(within(article).getByText("Blind copy to")).toBeTruthy();
    expect(within(article).getByText("sigma@example.org")).toBeTruthy();
    expect(reading).not.toHaveBeenCalled();

    // The server's message, chosen the way the keyboard chooses one.
    fireEvent.keyDown(await screen.findByRole("listbox"), { key: "ArrowDown" });

    await waitFor(() => expect(reading).toHaveBeenCalledWith("30"));
    expect(screen.queryByText("Blind copy to")).toBeNull();
  });

  it("shows the copy in the reader once the account is read back with the message from here", async () => {
    // Kept as it was written, the message would ask about its links in an outbox that let go of
    // it, and no link would open.
    let announce = (_change: unknown) => {};
    mailChanged.mockImplementation(async (handle) => {
      announce = handle as (change: unknown) => void;
      return () => {};
    });
    withSentMail();
    fireEvent.click(await screen.findByRole("button", { name: /^sent/i }));
    fireEvent.click(await screen.findByText("About Tuesday"));
    await screen.findByText("Blind copy to");
    sentFromHere.mockResolvedValue([]);
    copyOfSent.mockResolvedValue({ messageId: "31", folderId: "9" });

    announce({ accountId: "acc-1", arrived: 1, updated: 0, removed: 0 });

    await waitFor(() => expect(reading).toHaveBeenCalledWith("31"));
    expect(copyOfSent).toHaveBeenCalledWith(
      "acc-1",
      "<about-tuesday@example.com>",
    );
    expect(screen.queryByText("Blind copy to")).toBeNull();
  });

  it("lets go of the message from here once it has gone back to the drafts", async () => {
    let announce = (_change: unknown) => {};
    mailChanged.mockImplementation(async (handle) => {
      announce = handle as (change: unknown) => void;
      return () => {};
    });
    withSentMail();
    fireEvent.click(await screen.findByRole("button", { name: /^sent/i }));
    fireEvent.click(await screen.findByText("About Tuesday"));
    await screen.findByText("Blind copy to");
    sentFromHere.mockResolvedValue([]);

    announce({ accountId: "acc-1", arrived: 0, updated: 1, removed: 0 });

    await waitFor(() => expect(screen.queryByText("Blind copy to")).toBeNull());
    expect(copyOfSent).toHaveBeenCalledWith(
      "acc-1",
      "<about-tuesday@example.com>",
    );
    expect(reading).not.toHaveBeenCalled();
  });

  it("puts the message from here away when another folder is chosen", async () => {
    withSentMail();
    fireEvent.click(await screen.findByRole("button", { name: /^sent/i }));
    fireEvent.click(await screen.findByText("About Tuesday"));
    await screen.findByText("Blind copy to");

    fireEvent.click(screen.getByRole("button", { name: /^inbox/i }));

    await waitFor(() => expect(screen.queryByText("Blind copy to")).toBeNull());
    expect(screen.queryByText("sigma@example.org")).toBeNull();
  });
});

describe("App, the drafts folder", () => {
  /** A drafts folder whose server holds one draft, and nothing kept on this device. */
  const DRAFTS = {
    folderId: "12",
    name: "Drafts",
    role: "drafts" as const,
    total: 1,
    unread: 0,
    draftsHere: 0,
    canReceive: false,
    canBeChanged: false,
  };

  it("shows the draft the server holds, which the count beside it counts", async () => {
    // Saved by another client and brought in by a sync. The sidebar counts it, so the folder has
    // to show it -- listing only what is kept on this device, it would say it is empty.
    overview.mockResolvedValue(ONE_ACCOUNT);
    tree.mockResolvedValue(sidebar([{ ...ACCOUNT, folders: [INBOX, DRAFTS] }]));
    window_.mockImplementation(async (request) =>
      request.scope.kind === "folder" && request.scope.folderId === "12"
        ? {
            rows: [
              {
                inConversation: 1,
                conversationId: null,
                messageId: "30",
                folderId: "12",
                stopped: null,
                subject: "From the phone",
                sender: "zeta@example.com",
                preview: null,
                receivedAt: 1_700_000_000,
                unread: false,
                flagged: false,
                othersFlagged: false,
                leaving: false,
                arriving: false,
              },
            ],
            total: 1,
            viewEpoch: "1",
            notAnswering: [],
          }
        : { rows: [], total: 0, viewEpoch: "1", notAnswering: [] },
    );
    renderApp();

    fireEvent.click(await screen.findByRole("button", { name: /^drafts/i }));

    await waitFor(() =>
      expect(window_).toHaveBeenCalledWith(
        expect.objectContaining({ scope: { kind: "folder", folderId: "12" } }),
      ),
    );
    await waitFor(() => expect(keptHere).toHaveBeenCalledWith("acc-1"));
    expect(screen.queryByText("This folder is empty")).toBeNull();
  });

  it("reads the count again when a draft kept here is thrown away", async () => {
    overview.mockResolvedValue(ONE_ACCOUNT);
    tree.mockResolvedValue(
      sidebar([
        {
          ...ACCOUNT,
          folders: [INBOX, { ...DRAFTS, total: 0, draftsHere: 1 }],
        },
      ]),
    );
    keptHere.mockResolvedValue([
      {
        id: 4,
        recipients: "kappa@example.net",
        copies: "",
        blind: "",
        subject: "About Tuesday",
        body: "",
        answering: null,
        chain: [],
      },
    ]);
    renderApp();

    fireEvent.click(await screen.findByRole("button", { name: /^drafts/i }));
    await screen.findByText("About Tuesday");
    const before = tree.mock.calls.length;

    fireEvent.click(screen.getByRole("button", { name: /discard the draft/i }));

    await waitFor(() => expect(throwingAway).toHaveBeenCalledWith(4));
    await waitFor(() => expect(tree.mock.calls.length).toBeGreaterThan(before));
  });

  it("does not say there is nothing to read beside drafts kept here", async () => {
    // Told only what the server's half held, the pane said "nothing here to read" beside a list
    // of drafts it could see.
    overview.mockResolvedValue(ONE_ACCOUNT);
    tree.mockResolvedValue(
      sidebar([
        {
          ...ACCOUNT,
          folders: [INBOX, { ...DRAFTS, total: 0, draftsHere: 1 }],
        },
      ]),
    );
    keptHere.mockResolvedValue([
      {
        id: 4,
        recipients: "kappa@example.net",
        copies: "",
        blind: "",
        subject: "About Tuesday",
        body: "",
        answering: null,
        chain: [],
      },
    ]);
    renderApp();

    fireEvent.click(await screen.findByRole("button", { name: /^drafts/i }));
    await screen.findByText("About Tuesday");
    // Every answer in, so what the pane says is what it settled on rather than what it said first.
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(screen.getByText("Select a message to read it")).toBeTruthy();
    expect(screen.queryByText("Nothing here to read")).toBeNull();
  });

  it("reads the count again when what is being written is first kept", async () => {
    // Kept, it is on this device and in the folder the moment the window closes, so the number
    // beside Drafts counts it from then -- not from whenever a sync next happened to land.
    overview.mockResolvedValue(ONE_ACCOUNT);
    tree.mockResolvedValue(sidebar([{ ...ACCOUNT, folders: [INBOX, DRAFTS] }]));
    renderApp();

    const compose = await screen.findByRole("button", { name: /^compose$/i });
    await waitFor(() =>
      expect((compose as HTMLButtonElement).disabled).toBe(false),
    );
    fireEvent.click(compose);
    const before = tree.mock.calls.length;
    fireEvent.change(await screen.findByLabelText(/^Message$/), {
      target: { value: "about Tuesday" },
    });

    await waitFor(() => expect(keeping).toHaveBeenCalled());
    await waitFor(() => expect(tree.mock.calls.length).toBeGreaterThan(before));
  });
});

describe("App, a new message asked for over one being written", () => {
  /** A drafts folder holding one draft kept on this device, and nothing on the server. */
  const KEPT_HERE = {
    folderId: "12",
    name: "Drafts",
    role: "drafts" as const,
    total: 0,
    unread: 0,
    draftsHere: 1,
    canReceive: false,
    canBeChanged: false,
  };
  /** What an account whose drafts hold as much as they may answers every keep with. */
  const NO_ROOM = { code: "invalidRequest" as const, message: "", path: null };
  const field = (label: RegExp) =>
    screen.getByLabelText(label) as HTMLInputElement | HTMLTextAreaElement;

  /** The draft kept here: to Kappa, about Tuesday, and no text yet. */
  const ABOUT_TUESDAY = {
    id: 4,
    recipients: "kappa@example.net",
    copies: "",
    blind: "",
    subject: "About Tuesday",
    body: "",
    answering: null,
    chain: [],
  };

  /**
   * The window with `draft` opened from the drafts folder, ready for typing. `after` is drawn
   * beside the window, after it.
   */
  async function openTheDraft(draft = ABOUT_TUESDAY, after: ReactNode = null) {
    overview.mockResolvedValue(ONE_ACCOUNT);
    tree.mockResolvedValue(
      sidebar([{ ...ACCOUNT, folders: [INBOX, KEPT_HERE] }]),
    );
    keptHere.mockResolvedValue([draft]);
    render(
      <I18nProvider initial="en">
        <App />
        {after}
      </I18nProvider>,
    );
    fireEvent.click(await screen.findByRole("button", { name: /^drafts/i }));
    fireEvent.click(await screen.findByText(draft.subject || "(no subject)"));
    await waitFor(() => expect(field(/^Message$/).disabled).toBe(false));
  }

  it("waits for a draft being written to leave by its own way out, and loses nothing to keeps the drafts refuse", async () => {
    // Opened over the draft at once, the new message would take everything typed into it since it
    // was opened, without a word. Asked for by the button or by its key, it opens once the draft
    // has left the way the cross leaves it: asked about, and kept open over a keep that failed.
    keeping.mockRejectedValue(NO_ROOM);
    await openTheDraft();
    fireEvent.change(field(/^Message$/), {
      target: { value: "and the rest of it" },
    });

    fireEvent.click(screen.getByRole("button", { name: /^compose$/i }));
    expect(
      await screen.findByRole("alertdialog", { name: "Save this as a draft?" }),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Save as draft" }));

    expect((await screen.findByRole("alert")).textContent).toBe(
      "The app made a request the native core rejected",
    );
    expect(field(/^Message$/).value).toBe("and the rest of it");
    expect(field(/^To$/).value).toBe("kappa@example.net");
    expect(field(/^Subject$/).value).toBe("About Tuesday");

    // The question took the focus with it, so the window's own keys answer next.
    fireEvent.keyDown(window, { key: "c" });
    expect(
      await screen.findByRole("alertdialog", { name: "Save this as a draft?" }),
    ).toBeTruthy();
    expect(throwingAway).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Discard" }));

    // Thrown away, and the new message in its place.
    await waitFor(() => expect(throwingAway).toHaveBeenCalledWith(4));
    await waitFor(() => expect(field(/^To$/).value).toBe(""));
    expect(field(/^Subject$/).value).toBe("");
    expect(field(/^Message$/).value).toBe("");

    // Asked for again over the new message, the key finds a new message already there.
    fireEvent.change(field(/^Subject$/), {
      target: { value: "a new thought" },
    });
    fireEvent.keyDown(window, { key: "c" });
    await act(async () => {});
    expect(screen.queryByRole("alertdialog")).toBeNull();
    expect(field(/^Subject$/).value).toBe("a new thought");
  });

  it("waits for Escape to leave a draft being written by its own way out, and loses nothing to keeps the drafts refuse", async () => {
    // Escape takes the way out the cross takes. Closing the composer directly would lose everything
    // typed into the draft since its last kept version, and say nothing.
    keeping.mockRejectedValue(NO_ROOM);
    await openTheDraft();
    fireEvent.change(field(/^Message$/), {
      target: { value: "and the rest of it" },
    });

    // Pressed in the text, which is where the person is when they reach for it.
    fireEvent.keyDown(field(/^Message$/), { key: "Escape" });
    expect(
      await screen.findByRole("alertdialog", { name: "Save this as a draft?" }),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Save as draft" }));

    expect((await screen.findByRole("alert")).textContent).toBe(
      "The app made a request the native core rejected",
    );
    expect(field(/^Message$/).value).toBe("and the rest of it");
    expect(field(/^To$/).value).toBe("kappa@example.net");
    expect(field(/^Subject$/).value).toBe("About Tuesday");
  });

  it("lets go of the note of a draft the compose button leaves kept, and notes the new message under a name of its own", async () => {
    // Left for a new message, the draft stops being written: the core holds what the new one has
    // on screen, and nothing of the draft for the end of the application to write down again.
    keeping.mockResolvedValue(4);
    await openTheDraft();
    fireEvent.change(field(/^Message$/), {
      target: { value: "and the rest of it" },
    });
    expect(noting).toHaveBeenLastCalledWith(
      "acc-1",
      4,
      expect.objectContaining({ body: "and the rest of it" }),
    );
    const left = noting.mock.lastCall?.[2].writing;

    fireEvent.click(screen.getByRole("button", { name: /^compose$/i }));
    fireEvent.click(await screen.findByRole("button", { name: "Save as draft" }));
    await waitFor(() => expect(field(/^To$/).value).toBe(""));

    expect(forgetting).toHaveBeenCalledWith(left);
    fireEvent.change(field(/^Subject$/), {
      target: { value: "a new thought" },
    });
    expect(noting).toHaveBeenLastCalledWith(
      "acc-1",
      null,
      expect.objectContaining({ subject: "a new thought" }),
    );
    expect(noting.mock.lastCall?.[2].writing).not.toBe(left);
  });

  it("lets go of the note of a draft its key leaves thrown away, before the draft goes", async () => {
    keeping.mockResolvedValue(4);
    await openTheDraft();
    fireEvent.change(field(/^Message$/), {
      target: { value: "and the rest of it" },
    });
    const left = noting.mock.lastCall?.[2].writing;

    fireEvent.keyDown(window, { key: "c" });
    fireEvent.click(await screen.findByRole("button", { name: "Discard" }));
    await waitFor(() => expect(throwingAway).toHaveBeenCalledWith(4));
    await waitFor(() => expect(field(/^To$/).value).toBe(""));

    expect(forgetting).toHaveBeenCalledWith(left);
    expect(forgetting.mock.invocationCallOrder[0]).toBeLessThan(
      throwingAway.mock.invocationCallOrder[0] ?? Number.NaN,
    );
  });

  it("weighs a key pressed as a new message is drawn against that message, not the draft it replaced", async () => {
    // The window installs its keys again in an ordinary effect, after the drawing, so a key that
    // lands in between is heard by the listener installed while the draft was open. Weighed against
    // the draft, `c` would take the new message's own way out to open the message already open, and
    // the window would stay on its way out for good: every field refused, and every way out.
    //
    // Pressed here in the commit that draws the new message, from a layout effect drawn after the
    // window's: after everything the window publishes before the paint, before any of its ordinary
    // effects.
    let press: (key: string) => void = () => {};
    /** What To held as the key was pressed: empty is the new message's. */
    let pressedOver: string | undefined;
    function KeyBeforeTheEffects() {
      const [key, setKey] = useState<string | null>(null);
      press = setKey;
      useLayoutEffect(() => {
        if (key === null) return;
        pressedOver = (
          document.getElementById("compose-to") as HTMLInputElement | null
        )?.value;
        window.dispatchEvent(new KeyboardEvent("keydown", { key }));
      }, [key]);
      return null;
    }
    // Asked for in the turn that throws the draft away, so the key and the new message arrive in
    // one commit.
    throwingAway.mockImplementationOnce(async () => press("c"));
    await openTheDraft(ABOUT_TUESDAY, <KeyBeforeTheEffects />);

    fireEvent.click(screen.getByRole("button", { name: /^compose$/i }));
    fireEvent.click(await screen.findByRole("button", { name: "Discard" }));
    await waitFor(() => expect(pressedOver).toBe(""));
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 0));
    });

    expect(field(/^Subject$/).disabled).toBe(false);
    fireEvent.change(field(/^Subject$/), {
      target: { value: "a new thought" },
    });
    expect(field(/^Subject$/).value).toBe("a new thought");

    // And the cross still takes it away.
    fireEvent.click(screen.getByRole("button", { name: "Close this screen" }));
    fireEvent.click(await screen.findByRole("button", { name: "Discard" }));
    await waitFor(() =>
      expect(screen.queryByLabelText(/^Subject$/)).toBeNull(),
    );
  });

  it("leaves a draft opened with no To, Cc or subject where it is when a new message is asked for, whatever has been typed into it since", async () => {
    // Keyed as a new message is keyed, so a new message replaces nothing: nothing is asked, and
    // what the draft holds stays on screen.
    await openTheDraft({
      ...ABOUT_TUESDAY,
      recipients: "",
      subject: "",
      body: "just a body",
    });

    fireEvent.click(screen.getByRole("button", { name: /^compose$/i }));
    await act(async () => {});
    expect(screen.queryByRole("alertdialog")).toBeNull();
    fireEvent.keyDown(window, { key: "c" });
    await act(async () => {});
    expect(screen.queryByRole("alertdialog")).toBeNull();

    expect(field(/^Message$/).value).toBe("just a body");
    expect(throwingAway).not.toHaveBeenCalled();

    // The key is what the draft opened with, so a To and a subject typed into it since change
    // nothing either.
    fireEvent.change(field(/^To$/), { target: { value: "zeta@example.com" } });
    fireEvent.change(field(/^Subject$/), { target: { value: "Lunch" } });
    fireEvent.click(screen.getByRole("button", { name: /^compose$/i }));
    await act(async () => {});
    expect(screen.queryByRole("alertdialog")).toBeNull();
    fireEvent.keyDown(window, { key: "c" });
    await act(async () => {});
    expect(screen.queryByRole("alertdialog")).toBeNull();

    expect(field(/^To$/).value).toBe("zeta@example.com");
    expect(field(/^Subject$/).value).toBe("Lunch");
    expect(field(/^Message$/).value).toBe("just a body");
    expect(throwingAway).not.toHaveBeenCalled();
  });

  it("asks about a draft opened with a To and subject when a new message is asked for, even once both are cleared", async () => {
    // What it opened with decides, not what it holds. Cleared of both, the draft would otherwise
    // pass for a new message, and the text still in it would never be asked about.
    keeping.mockResolvedValue(4);
    await openTheDraft({ ...ABOUT_TUESDAY, body: "see you then" });
    fireEvent.change(field(/^To$/), { target: { value: "" } });
    fireEvent.change(field(/^Subject$/), { target: { value: "" } });

    fireEvent.click(screen.getByRole("button", { name: /^compose$/i }));
    expect(
      await screen.findByRole("alertdialog", { name: "Save this as a draft?" }),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Save as draft" }));

    // Kept under its own number as it stood, and the new message in its place.
    await waitFor(() => expect(field(/^Message$/).value).toBe(""));
    expect(keeping).toHaveBeenLastCalledWith(
      expect.anything(),
      4,
      expect.objectContaining({
        recipients: "",
        subject: "",
        body: "see you then",
      }),
    );
    expect(throwingAway).not.toHaveBeenCalled();
  });

  it("leaves a new message being written as it is when a new message is asked for", async () => {
    // The fields would be filled as they are, so there is nothing to replace, and a question
    // would be about leaving a message nobody asked to leave.
    overview.mockResolvedValue(ONE_ACCOUNT);
    keeping.mockRejectedValue(NO_ROOM);
    renderApp();
    const compose = await screen.findByRole("button", { name: /^compose$/i });
    await waitFor(() =>
      expect((compose as HTMLButtonElement).disabled).toBe(false),
    );
    fireEvent.click(compose);
    fireEvent.change(await screen.findByLabelText(/^Subject$/), {
      target: { value: "half a thought" },
    });

    fireEvent.click(compose);
    await act(async () => {});
    expect(screen.queryByRole("alertdialog")).toBeNull();
    fireEvent.keyDown(window, { key: "c" });
    await act(async () => {});
    expect(screen.queryByRole("alertdialog")).toBeNull();

    expect(field(/^Subject$/).value).toBe("half a thought");
  });
});

describe("reading, as the window does it", () => {
  const ARCHIVE = {
    folderId: "2",
    name: "Archive",
    role: "archive" as const,
    total: 1,
    unread: 0,
    draftsHere: 0,
    canReceive: true,
    canBeChanged: false,
  };

  /** The folder its account's server marks for junk. */
  const JUNK = {
    ...ARCHIVE,
    folderId: "6",
    name: "Junk",
    role: "junk" as const,
  };
  const JUNK_KEY = {
    key: "J",
    code: "KeyJ",
    metaKey: true,
    shiftKey: true,
  };

  /** A row of the list, unread, under the subject given. */
  function row(messageId: string, folderId: string) {
    return {
      inConversation: 1,
      conversationId: null,
      messageId,
      folderId,
      stopped: null,
      subject: `About ${messageId}`,
      sender: "zeta@example.com",
      preview: null,
      receivedAt: 1_700_000_000,
      unread: true,
      flagged: false,
      othersFlagged: false,
      leaving: false,
      arriving: false,
    };
  }

  // The list draws only the rows that fit its viewport, and this environment measures every
  // element as nothing: it is given a size here, and has it taken away again after.
  const measured = {
    observer: globalThis.ResizeObserver,
    rect: HTMLElement.prototype.getBoundingClientRect,
    scroll: HTMLElement.prototype.scrollTo,
    heights: (["clientHeight", "offsetHeight"] as const).map(
      (property) =>
        [
          property,
          Object.getOwnPropertyDescriptor(HTMLElement.prototype, property),
        ] as const,
    ),
  };
  beforeAll(() => {
    class MeasuringObserver {
      constructor(private readonly callback: ResizeObserverCallback) {}
      observe() {
        this.callback([], this as unknown as ResizeObserver);
      }
      unobserve() {}
      disconnect() {}
    }
    globalThis.ResizeObserver =
      MeasuringObserver as unknown as typeof ResizeObserver;
    for (const property of ["clientHeight", "offsetHeight"] as const) {
      Object.defineProperty(HTMLElement.prototype, property, {
        configurable: true,
        get: () => 600,
      });
    }
    HTMLElement.prototype.getBoundingClientRect = () =>
      ({
        width: 900,
        height: 600,
        top: 0,
        left: 0,
        right: 900,
        bottom: 600,
        x: 0,
        y: 0,
      }) as DOMRect;
    HTMLElement.prototype.scrollTo = () => {};
  });
  afterAll(() => {
    globalThis.ResizeObserver = measured.observer;
    HTMLElement.prototype.getBoundingClientRect = measured.rect;
    HTMLElement.prototype.scrollTo = measured.scroll;
    for (const [property, was] of measured.heights) {
      if (was) Object.defineProperty(HTMLElement.prototype, property, was);
      else
        delete (HTMLElement.prototype as unknown as Record<string, unknown>)[
          property
        ];
    }
  });

  beforeEach(() => {
    overview.mockResolvedValue(ONE_ACCOUNT);
    tree.mockResolvedValue(
      sidebar([{ ...ACCOUNT, folders: [INBOX, ARCHIVE] }]),
    );
    window_.mockImplementation(async (request) => {
      const folder =
        request.scope.kind === "folder" ? request.scope.folderId : "1";
      const rows =
        folder === "2" ? [row("a-1", "2")] : [row("m-1", "1"), row("m-2", "1")];
      return { rows, total: rows.length, viewEpoch: "1", notAnswering: [] };
    });
  });

  /** The message the reader shows for an identifier, under the subject its row has. */
  function details(messageId: string): MessageDetailsDto {
    return {
      messageId,
      subject: `About ${messageId}`,
      sender: "Zeta Quorin",
      senderAddress: "zeta@example.com",
      to: { shown: ["someone@example.com"], all: 1 },
      cc: { shown: [], all: 0 },
      receivedAt: 1_700_000_000,
      unread: false,
      bodyState: "headersOnly",
      accountId: "acc-1",
      addressedToMore: false,
      named: null,
      chain: [],
      placements: [{ folderId: "1", folderName: "INBOX", folderRole: "inbox" }],
      flaggedIn: [],
      archive: ARCHIVE.folderId,
      junk: [JUNK.folderId],
    };
  }

  /** The reader's own Archive, not the folder of that name or a row's button. */
  function theReadersArchive(): HTMLElement {
    const button = screen
      .getAllByRole("button", { name: "Archive" })
      .find(
        (one) => !one.closest("nav") && !one.closest("[role=listbox]"),
      );
    if (!button) throw new Error("the reader offers no Archive");
    return button;
  }

  /** The copy of the reader on its way out, while it is. */
  function leaving(): HTMLElement | null {
    return document.querySelector<HTMLElement>("[data-leaving]");
  }

  it("files a message dragged from the list onto a folder in the sidebar, as Move To does", async () => {
    // The list and the sidebar know nothing of each other: what one picks up, the other hears of
    // through the window's one carried value, and a folder takes it where Move To would offer it.
    moving.mockResolvedValue(true);
    renderApp();
    const row = (await screen.findByText("About m-1")).closest<HTMLElement>(
      "[role=option]",
    )!;
    const folder = (
      await screen.findAllByRole("button", { name: "Archive" })
    ).find((one) => one.closest("nav") !== null)!;
    // Until the list has read the folders its Move To offers nowhere, and neither does a drag.
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    const began = fireEvent.dragStart(row, {
      dataTransfer: { setData: vi.fn(), effectAllowed: "" },
    });
    const taken = !fireEvent.dragOver(folder, {
      dataTransfer: { types: [CARRYING_MAIL], dropEffect: "" },
    });
    fireEvent.drop(folder, { dataTransfer: { types: [CARRYING_MAIL] } });

    expect(began, "the row could not be picked up").toBe(true);
    expect(taken, "the folder did not take the drop").toBe(true);
    await waitFor(() => expect(moving).toHaveBeenCalledWith("m-1", "1", "2"));
    expect(moving).toHaveBeenCalledTimes(1);
  });

  it("offers a folder made in the sidebar among the places the list's Move To files to", async () => {
    makingFolder.mockResolvedValue(undefined);
    renderApp();
    await screen.findByText("About m-1");
    const inbox = (await screen.findAllByRole("button", { name: /Inbox/ })).find(
      (one) => one.closest("nav") !== null,
    )!;

    fireEvent.contextMenu(inbox);
    fireEvent.click(
      await screen.findByRole("menuitem", {
        name: "New folder in this account…",
      }),
    );
    const field = await screen.findByRole("textbox", { name: "Folder name" });
    tree.mockResolvedValue(
      sidebar([
        {
          ...ACCOUNT,
          folders: [
            INBOX,
            ARCHIVE,
            { ...ARCHIVE, folderId: "12", name: "Receipts", role: "custom", canBeChanged: true },
          ],
        },
      ]),
    );
    fireEvent.change(field, { target: { value: "Receipts" } });
    fireEvent.click(screen.getByRole("button", { name: "Create" }));
    await waitFor(() =>
      expect(makingFolder).toHaveBeenCalledWith("acc-1", "Receipts"),
    );
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());

    // The list reads its own copy of the folders, which only the window tells it to read again.
    fireEvent.contextMenu(screen.getByText("About m-1"));
    fireEvent.keyDown(
      await screen.findByRole("menuitem", { name: "Move to" }),
      { key: "ArrowRight" },
    );
    expect(
      await screen.findByRole("menuitem", { name: "Receipts" }),
    ).toBeTruthy();
  });

  it("slides the message filed away out over the next one, which opens under it", async () => {
    reading.mockImplementation(async (messageId: string) => details(messageId));
    archiving.mockResolvedValue(true);
    renderApp();
    fireEvent.click(await screen.findByText("About m-1"));
    await screen.findByRole("heading", { name: "About m-1" });

    fireEvent.click(theReadersArchive());

    // The one being read leaves whole, as it was drawn, out of reach of anybody's keys or ears.
    await waitFor(() => expect(leaving()).not.toBeNull());
    const layer = leaving()!;
    expect(layer.textContent).toContain("About m-1");
    expect(layer.getAttribute("aria-hidden")).toBe("true");
    expect(layer.hasAttribute("inert")).toBe(true);
    const classes = layer.className.split(/\s+/);
    expect(classes).toContain("slide-out-to-right");
    expect(classes).toContain("rtl:slide-out-to-left");
    // None of it for somebody who asked for less motion, who is shown the next one at once.
    expect(classes).toContain("motion-reduce:hidden");

    // The next one opens under it, and is the one a reader is told about.
    expect(
      await screen.findByRole("heading", { name: "About m-2" }),
    ).toBeTruthy();
    expect(reading).toHaveBeenLastCalledWith("m-2");

    // Gone once it has slid out.
    await waitFor(() => expect(leaving()).toBeNull());
    expect(screen.getByRole("heading", { name: "About m-2" })).toBeTruthy();
  });

  it("opens on the message the core names as it starts, chosen in the list", async () => {
    // The build made for screenshots names one. Every other build names none, and the window
    // opens on nothing, which every other test here starts from.
    opening.mockResolvedValue({ messageId: "m-2", folderId: "1" });
    reading.mockImplementation(async (messageId: string) => details(messageId));
    renderApp();

    expect(
      await screen.findByRole("heading", { name: "About m-2" }),
    ).toBeTruthy();
    expect(reading).toHaveBeenCalledWith("m-2");
    await waitFor(() =>
      expect(
        screen
          .getAllByRole("option")
          .filter((row) => row.getAttribute("aria-selected") === "true")
          .map((row) => row.textContent),
      ).toEqual([expect.stringContaining("About m-2")]),
    );
  });

  it("leaves the message where it is when it is only marked read", async () => {
    reading.mockImplementation(async (messageId: string) => details(messageId));
    renderApp();

    fireEvent.click(await screen.findByText("About m-1"));
    await screen.findByText("Marked read");
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(leaving()).toBeNull();
    expect(screen.getByRole("heading", { name: "About m-1" })).toBeTruthy();
  });

  it("leaves the reader as it is when a message other than the one being read is filed", async () => {
    reading.mockImplementation(async (messageId: string) => details(messageId));
    archiving.mockResolvedValue(true);
    renderApp();
    fireEvent.click(await screen.findByText("About m-1"));
    await screen.findByRole("heading", { name: "About m-1" });

    fireEvent.contextMenu(screen.getByText("About m-2"));
    fireEvent.click(await screen.findByRole("menuitem", { name: "Archive" }));
    await waitFor(() => expect(archiving).toHaveBeenCalledWith("m-2", "1"));
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(leaving()).toBeNull();
    expect(screen.getByRole("heading", { name: "About m-1" })).toBeTruthy();
  });

  it("does not answer the message on its way out", async () => {
    // It keeps what it was asked when it left. Handed the window's count as it goes on, a key
    // pressed while it slides would answer a message somebody has just filed away.
    reading.mockImplementation(async (messageId: string) => details(messageId));
    archiving.mockResolvedValue(true);
    answering.mockReturnValue(new Promise(() => {}));
    renderApp();
    fireEvent.click(await screen.findByText("About m-1"));
    await screen.findByRole("heading", { name: "About m-1" });

    fireEvent.click(theReadersArchive());
    await waitFor(() => expect(leaving()).not.toBeNull());
    fireEvent.keyDown(window, { key: "r" });
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(answering).not.toHaveBeenCalledWith("m-1", expect.anything());
  });

  it("passes the message being read on by key, opening the composer with what it carries", async () => {
    reading.mockImplementation(async (messageId: string) => details(messageId));
    forwarding.mockResolvedValue({
      to: ["kappa@example.net"],
      cc: [],
      text: "Shall we?",
      files: [{ token: "t1", name: "report.pdf", bytes: "2048" }],
      leftBehind: [],
      original: null,
    });
    renderApp();
    fireEvent.click(await screen.findByText("About m-1"));
    await screen.findByRole("heading", { name: "About m-1" });

    fireEvent.keyDown(window, { key: "f" });

    const subject = await screen.findByLabelText(/^subject$/i);
    expect(forwarding).toHaveBeenCalledWith("m-1", false);
    expect((subject as HTMLInputElement).value).toBe("Fwd: About m-1");
    expect(screen.getByText("report.pdf")).toBeTruthy();
    expect((screen.getByLabelText(/^message$/i) as HTMLTextAreaElement).value)
      .toContain("---------- Forwarded message ----------");
    expect((screen.getByLabelText(/^to$/i) as HTMLInputElement).value).toBe("");
  });

  it("does not pass the message on, on its way out", async () => {
    // What it was asked to pass on is frozen as it leaves, as what it was asked to answer is.
    reading.mockImplementation(async (messageId: string) => details(messageId));
    archiving.mockResolvedValue(true);
    forwarding.mockReturnValue(new Promise(() => {}));
    renderApp();
    fireEvent.click(await screen.findByText("About m-1"));
    await screen.findByRole("heading", { name: "About m-1" });

    fireEvent.click(theReadersArchive());
    await waitFor(() => expect(leaving()).not.toBeNull());
    fireEvent.keyDown(window, { key: "f" });
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(forwarding).not.toHaveBeenCalledWith("m-1", expect.anything());
  });

  it("opens a new message for a mail link followed in the message being read", async () => {
    reading.mockImplementation(async (messageId: string) => details(messageId));
    let followed = null as ((link: LinkAsked) => void) | null;
    messageLinks.mockImplementation(async (handler) => {
      followed = handler;
      return () => {};
    });
    writingFrom.mockResolvedValue({
      to: ["kappa@example.net"],
      cc: [],
      bcc: [],
      subject: "About Tuesday",
      body: "",
    });
    renderApp();
    fireEvent.click(await screen.findByText("About m-1"));
    await screen.findByRole("heading", { name: "About m-1" });
    await waitFor(() => expect(followed).not.toBeNull());

    act(() => {
      followed?.({
        name: "m-link",
        host: "",
        hostAsWritten: null,
        url: "mailto:kappa@example.net",
        tagsRemoved: 0,
        says: null,
        alwaysAsked: false,
        mailto: true,
      });
    });

    const to = (await screen.findByLabelText(/^to$/i)) as HTMLInputElement;
    await waitFor(() => expect(to.value).toBe("kappa@example.net"));
    expect(writingFrom).toHaveBeenCalledWith("m-link");
    expect(
      (screen.getByLabelText(/^subject$/i) as HTMLInputElement).value,
    ).toBe("About Tuesday");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  describe("a link followed in a message", () => {
    const LINK: LinkAsked = {
      name: "held-1",
      host: "example.com",
      hostAsWritten: null,
      url: "https://example.com/agenda",
      tagsRemoved: 0,
      says: null,
      alwaysAsked: false,
      mailto: false,
    };
    /** Whoever listens now, which is the message on the screen. */
    let followed: ((link: LinkAsked) => void) | null = null;

    beforeEach(() => {
      reading.mockImplementation(async (messageId: string) =>
        details(messageId),
      );
      drawing.mockResolvedValue({
        name: "b-1",
        url: "lyomsg://localhost/b-1",
        kind: "html",
        remoteBlocked: 0,
        remoteInvisible: 0,
        remoteNotShown: 0,
        remoteNotHad: 0,
        truncated: false,
        attachments: [],
      });
      openingLink.mockReset();
      openingLink.mockResolvedValue(undefined);
      followed = null;
      messageLinks.mockImplementation(async (handler) => {
        followed = handler;
        return () => {
          if (followed === handler) followed = null;
        };
      });
    });

    async function openAMessage() {
      renderApp();
      fireEvent.click(await screen.findByText("About m-1"));
      await screen.findByTitle("Message body");
      await waitFor(() => expect(followed).not.toBeNull());
    }

    /** The settings as they were read, with the question about links turned off in them. */
    async function withTheQuestionOff() {
      const stored = await client.getPreferences();
      preferences.mockResolvedValue({ ...stored, askBeforeLinks: false });
    }

    it("opens at once where the settings turn the question off", async () => {
      await withTheQuestionOff();
      await openAMessage();

      act(() => followed?.(LINK));

      await waitFor(() => expect(openingLink).toHaveBeenCalledWith("held-1"));
      expect(screen.queryByRole("dialog")).toBeNull();
    });

    it("is asked about where the settings could not be read", async () => {
      preferences.mockRejectedValue(new Error("no"));
      await openAMessage();

      act(() => followed?.(LINK));

      expect(
        await screen.findByRole("dialog", { name: "Open this link?" }),
      ).toBeTruthy();
      expect(openingLink).not.toHaveBeenCalled();
    });

    it("opens at once in a message being passed on too", async () => {
      await withTheQuestionOff();
      forwarding.mockResolvedValue({
        to: [],
        cc: [],
        text: "",
        files: [],
        leftBehind: [],
        original: "t-original",
      });
      await openAMessage();
      fireEvent.keyDown(window, { key: "f" });
      await screen.findByLabelText(/^subject$/i);
      await waitFor(() => expect(followed).not.toBeNull());

      act(() => followed?.(LINK));

      await waitFor(() => expect(openingLink).toHaveBeenCalledWith("held-1"));
      expect(screen.queryByRole("dialog")).toBeNull();
    });
  });

  it("opens a new message to an address pressed in the header of the message being read", async () => {
    reading.mockImplementation(async (messageId: string) => details(messageId));
    renderApp();
    fireEvent.click(await screen.findByText("About m-1"));
    await screen.findByRole("heading", { name: "About m-1" });

    fireEvent.click(
      screen.getByRole("button", { name: "Write to zeta@example.com" }),
    );

    const to = (await screen.findByLabelText(/^to$/i)) as HTMLInputElement;
    await waitFor(() => expect(to.value).toBe("zeta@example.com"));
    expect(
      (screen.getByLabelText(/^subject$/i) as HTMLInputElement).value,
    ).toBe("");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("answers everybody on the message being read by its letter", async () => {
    reading.mockImplementation(async (messageId: string) => details(messageId));
    answering.mockReturnValue(new Promise(() => {}));
    renderApp();
    fireEvent.click(await screen.findByText("About m-1"));
    await screen.findByRole("heading", { name: "About m-1" });

    fireEvent.keyDown(window, { key: "a", code: "KeyA" });

    await waitFor(() => expect(answering).toHaveBeenCalledWith("m-1", true));
  });

  it("answers by the chords mail applications use, the sender alone or everybody", async () => {
    reading.mockImplementation(async (messageId: string) => details(messageId));
    answering.mockReturnValue(new Promise(() => {}));
    renderApp();
    fireEvent.click(await screen.findByText("About m-1"));
    await screen.findByRole("heading", { name: "About m-1" });

    fireEvent.keyDown(window, {
      key: "R",
      code: "KeyR",
      metaKey: true,
      shiftKey: true,
    });

    await waitFor(() => expect(answering).toHaveBeenCalledWith("m-1", true));
    expect(answering).toHaveBeenCalledTimes(1);
  });

  it("answers the sender alone by the chord without Shift", async () => {
    reading.mockImplementation(async (messageId: string) => details(messageId));
    answering.mockReturnValue(new Promise(() => {}));
    renderApp();
    fireEvent.click(await screen.findByText("About m-1"));
    await screen.findByRole("heading", { name: "About m-1" });

    fireEvent.keyDown(window, { key: "r", code: "KeyR", ctrlKey: true });

    await waitFor(() => expect(answering).toHaveBeenCalledWith("m-1", false));
  });

  it("writes a new message by its chord", async () => {
    renderApp();
    await screen.findByText("About m-1");

    fireEvent.keyDown(window, { key: "n", code: "KeyN", metaKey: true });

    expect(await screen.findByLabelText(/^subject$/i)).toBeTruthy();
  });

  it("throws the message being read away by its chord", async () => {
    reading.mockImplementation(async (messageId: string) => details(messageId));
    deleting.mockReturnValue(new Promise(() => {}));
    renderApp();
    fireEvent.click(await screen.findByText("About m-1"));
    await screen.findByRole("heading", { name: "About m-1" });
    (document.activeElement as HTMLElement | null)?.blur();

    fireEvent.keyDown(window, {
      key: "Backspace",
      code: "Backspace",
      metaKey: true,
    });

    await waitFor(() =>
      expect(deleting).toHaveBeenCalledWith("m-1", "1", false),
    );
    expect(deleting).toHaveBeenCalledTimes(1);
  });

  it("throws away once when the list answered the same chord itself", async () => {
    // The list throws its selection away on Delete and Backspace however they are held; the
    // window hearing the same key after it must not throw the message away a second time.
    reading.mockImplementation(async (messageId: string) => details(messageId));
    deleting.mockReturnValue(new Promise(() => {}));
    renderApp();
    fireEvent.click(await screen.findByText("About m-1"));
    await screen.findByRole("heading", { name: "About m-1" });
    const list = screen.getByRole("listbox");
    act(() => list.focus());

    fireEvent.keyDown(list, { key: "Backspace", code: "Backspace", metaKey: true });
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(deleting).toHaveBeenCalledTimes(1);
  });

  it("leaves the chords to the text where somebody types", async () => {
    // Cmd+Backspace in a field deletes a line of what is typed, and Ctrl+R there is nothing of
    // the window's either.
    reading.mockImplementation(async (messageId: string) => details(messageId));
    renderApp();
    fireEvent.click(await screen.findByText("About m-1"));
    await screen.findByRole("heading", { name: "About m-1" });
    const field = screen.getByPlaceholderText("Search mail");
    field.focus();

    fireEvent.keyDown(field, { key: "Backspace", code: "Backspace", metaKey: true });
    fireEvent.keyDown(field, { key: "r", code: "KeyR", ctrlKey: true });
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(deleting).not.toHaveBeenCalled();
    expect(answering).not.toHaveBeenCalled();
  });

  it("does not throw away or answer everybody on the message on its way out", async () => {
    // What it was asked when it left is frozen as it leaves, as the other keys' counts are. Filed
    // from the list rather than by the reader's own button, so the copy leaving is not one that
    // is already busy filing and would refuse anyway.
    reading.mockImplementation(async (messageId: string) => details(messageId));
    archiving.mockResolvedValue(true);
    deleting.mockReturnValue(new Promise(() => {}));
    answering.mockReturnValue(new Promise(() => {}));
    renderApp();
    fireEvent.click(await screen.findByText("About m-1"));
    await screen.findByRole("heading", { name: "About m-1" });

    fireEvent.contextMenu(screen.getAllByText("About m-1")[0]);
    fireEvent.click(await screen.findByRole("menuitem", { name: "Archive" }));
    await waitFor(() => expect(archiving).toHaveBeenCalledWith("m-1", "1"));
    await waitFor(() => expect(leaving()).not.toBeNull());
    (document.activeElement as HTMLElement | null)?.blur();
    fireEvent.keyDown(window, { key: "Backspace", code: "Backspace", metaKey: true });
    fireEvent.keyDown(window, { key: "a", code: "KeyA" });
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(deleting).not.toHaveBeenCalledWith("m-1", expect.anything());
    expect(answering).not.toHaveBeenCalledWith("m-1", expect.anything());
  });

  describe("the key for junk, over the message being read", () => {
    async function openIn(folderId: string) {
      tree.mockResolvedValue(
        sidebar([{ ...ACCOUNT, folders: [INBOX, ARCHIVE, JUNK] }]),
      );
      window_.mockImplementation(async () => {
        const rows = [row("m-1", folderId), row("m-2", folderId)];
        return { rows, total: rows.length, viewEpoch: "1", notAnswering: [] };
      });
      reading.mockImplementation(async (messageId: string) =>
        details(messageId),
      );
      renderApp();
      fireEvent.click(await screen.findByText("About m-1"));
      await screen.findByRole("heading", { name: "About m-1" });
      (document.activeElement as HTMLElement | null)?.blur();
    }

    it.each([
      ["moves it to junk", "1", true, "Moved to junk"],
      ["lets it out of junk into the inbox", JUNK.folderId, false, "Moved to the inbox"],
    ])("%s, and says so under the list", async (_what, folderId, to, said) => {
      await openIn(folderId);

      fireEvent.keyDown(window, JUNK_KEY);

      await waitFor(() =>
        expect(junking).toHaveBeenCalledWith(
          [{ messageId: "m-1", folderId }],
          to,
        ),
      );
      expect(await screen.findByText(said)).toBeTruthy();
      await waitFor(() => expect(screen.queryByText("About m-1")).toBeNull());
      expect(junking).toHaveBeenCalledTimes(1);
    });

    it("moves one message however long it is held down", async () => {
      await openIn("1");

      fireEvent.keyDown(window, JUNK_KEY);
      await screen.findByRole("heading", { name: "About m-2" });
      await act(async () => {
        fireEvent.keyDown(window, { ...JUNK_KEY, repeat: true });
      });

      expect(junking).toHaveBeenCalledTimes(1);
    });

    it("leaves it where it is while somebody types", async () => {
      await openIn("1");
      const field = screen.getByPlaceholderText("Search mail");
      field.focus();

      await act(async () => {
        fireEvent.keyDown(field, JUNK_KEY);
      });

      expect(junking).not.toHaveBeenCalled();
    });
  });

  describe("the keys that archive, move and go to an unread message", () => {
    const ARCHIVE_KEY =
      systemHere() === "mac"
        ? { key: "a", code: "KeyA", metaKey: true, ctrlKey: true }
        : { key: "A", code: "KeyA", ctrlKey: true, shiftKey: true };
    const MOVE_KEY = { key: "M", code: "KeyM", metaKey: true, shiftKey: true };
    const M_2 = { row: 1, messageId: "m-2", conversationId: null };
    const aWhile = () => new Promise((resolve) => setTimeout(resolve, 20));

    async function openTheFirst() {
      reading.mockImplementation(async (messageId: string) =>
        details(messageId),
      );
      renderApp();
      fireEvent.click(await screen.findByText("About m-1"));
      await screen.findByRole("heading", { name: "About m-1" });
      (document.activeElement as HTMLElement | null)?.blur();
    }

    it("archives the message being read, once however long the key is held", async () => {
      await openTheFirst();

      fireEvent.keyDown(window, ARCHIVE_KEY);
      await waitFor(() => expect(archiving).toHaveBeenCalledWith("m-1", "1"));
      await screen.findByRole("heading", { name: "About m-2" });
      await act(async () => {
        fireEvent.keyDown(window, { ...ARCHIVE_KEY, repeat: true });
      });

      expect(archiving).toHaveBeenCalledTimes(1);
    });

    it("goes on throwing away for as long as the key for it is held", async () => {
      deleting.mockResolvedValue(true);
      await openTheFirst();
      const held = { key: "Backspace", code: "Backspace", metaKey: true };

      fireEvent.keyDown(window, held);
      await waitFor(() =>
        expect(deleting).toHaveBeenCalledWith("m-1", "1", false),
      );
      await screen.findByRole("heading", { name: "About m-2" });
      fireEvent.keyDown(window, { ...held, repeat: true });

      await waitFor(() =>
        expect(deleting).toHaveBeenCalledWith("m-2", "1", false),
      );
    });

    it("goes to the next unread message by n and to the previous one by p", async () => {
      await openTheFirst();
      unreadFor.mockResolvedValue(M_2);

      fireEvent.keyDown(window, { key: "n", code: "KeyN" });
      await screen.findByRole("heading", { name: "About m-2" });
      expect(unreadFor.mock.lastCall?.[0]).toMatchObject({
        from: { row: 0, reading: "m-1", inside: false },
        up: false,
      });

      unreadFor.mockResolvedValue({ ...M_2, row: 0, messageId: "m-1" });
      fireEvent.keyDown(window, { key: "p", code: "KeyP" });
      await screen.findByRole("heading", { name: "About m-1" });
      expect(unreadFor.mock.lastCall?.[0]).toMatchObject({
        from: { row: 1, reading: "m-2", inside: false },
        up: true,
      });
      expect(unreadFor).toHaveBeenCalledTimes(2);
    });

    it("answers the same keys on a keyboard of another script", async () => {
      // A Russian one: т and з where an American keyboard has N and P, and ф where it has A.
      await openTheFirst();
      answering.mockReturnValue(new Promise(() => {}));
      unreadFor.mockResolvedValue(M_2);

      fireEvent.keyDown(window, { key: "т", code: "KeyN" });
      await screen.findByRole("heading", { name: "About m-2" });
      expect(unreadFor.mock.lastCall?.[0]).toMatchObject({ up: false });

      unreadFor.mockResolvedValue({ ...M_2, row: 0, messageId: "m-1" });
      fireEvent.keyDown(window, { key: "з", code: "KeyP" });
      await screen.findByRole("heading", { name: "About m-1" });
      expect(unreadFor.mock.lastCall?.[0]).toMatchObject({ up: true });

      fireEvent.keyDown(window, { key: "ф", code: "KeyA" });
      await waitFor(() => expect(answering).toHaveBeenCalledWith("m-1", true));
    });

    it.each([
      ["the slash", "/"],
      ["the key in its place on a Hindi keyboard", "य"],
    ])("goes to the search by %s, and types nothing there", async (_, key) => {
      await openTheFirst();
      const search = screen.getByPlaceholderText("Search mail");
      expect(document.activeElement).not.toBe(search);

      // Held back, or the key would be the first letter of what is searched for.
      expect(fireEvent.keyDown(window, { key, code: "Slash" })).toBe(false);

      expect(document.activeElement).toBe(search);
      expect(fireEvent.keyDown(search, { key, code: "Slash" })).toBe(true);
    });

    it("goes on by one message for a key held down", async () => {
      await openTheFirst();

      await act(async () => {
        fireEvent.keyDown(window, { key: "n", code: "KeyN" });
        fireEvent.keyDown(window, { key: "n", code: "KeyN", repeat: true });
        fireEvent.keyDown(window, { key: "n", code: "KeyN", repeat: true });
      });

      expect(unreadFor).toHaveBeenCalledTimes(1);
    });

    it("leaves every one of them to the text where somebody types", async () => {
      await openTheFirst();
      const field = screen.getByPlaceholderText("Search mail");
      field.focus();

      for (const key of [
        ARCHIVE_KEY,
        MOVE_KEY,
        { key: "n", code: "KeyN" },
        { key: "p", code: "KeyP" },
        { key: "т", code: "KeyN" },
        { key: "с", code: "KeyC" },
      ])
        expect(fireEvent.keyDown(field, key), key.key).toBe(true);
      await act(aWhile);

      expect(archiving).not.toHaveBeenCalled();
      expect(unreadFor).not.toHaveBeenCalled();
      expect(screen.queryByRole("menu")).toBeNull();
    });

    it("opens the menu of folders, which keeps the letters typed in it", async () => {
      // A `c` typed for a folder's name starts no message, and an `n` goes nowhere.
      await openTheFirst();

      fireEvent.keyDown(window, MOVE_KEY);
      const menu = await screen.findByRole("menu");
      await within(menu).findAllByRole("menuitem");
      for (const key of ["c", "n", "p", "r", "a", "f", "/", "?"])
        fireEvent.keyDown(document.activeElement ?? menu, { key });
      for (const key of [
        ARCHIVE_KEY,
        { key: "с", code: "KeyC" },
        { key: "т", code: "KeyN" },
      ])
        fireEvent.keyDown(document.activeElement ?? menu, key);
      await act(aWhile);

      expect(screen.queryByLabelText(/^subject$/i)).toBeNull();
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(unreadFor).not.toHaveBeenCalled();
      expect(answering).not.toHaveBeenCalled();
      expect(archiving).not.toHaveBeenCalled();
      expect(screen.getByRole("menu")).toBe(menu);
    });

    it("keeps the letters in a row's menu as well, and gives them back once it is closed", async () => {
      await openTheFirst();
      fireEvent.contextMenu(screen.getAllByText("About m-1")[0]);
      const menu = await screen.findByRole("menu");

      fireEvent.keyDown(menu, { key: "n", code: "KeyN" });
      await act(aWhile);
      expect(unreadFor).not.toHaveBeenCalled();

      fireEvent.keyDown(menu, { key: "Escape" });
      await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
      fireEvent.keyDown(window, { key: "n", code: "KeyN" });
      await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(1));
    });

    it("closes a menu by Escape and leaves the message being written behind it", async () => {
      await openTheFirst();
      fireEvent.keyDown(window, { key: "c", code: "KeyC" });
      const subject = await screen.findByLabelText(/^subject$/i);
      fireEvent.contextMenu(screen.getByRole("button", { name: /^archive/i }));
      const menu = await screen.findByRole("menu");

      fireEvent.keyDown(menu, { key: "Escape" });
      await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
      await act(aWhile);
      expect(screen.getByLabelText(/^subject$/i)).toBe(subject);

      fireEvent.keyDown(window, { key: "Escape" });
      await waitFor(() =>
        expect(screen.queryByLabelText(/^subject$/i)).toBeNull(),
      );
    });

    it("stays still under the question about throwing away for good", async () => {
      // Whatever is behind the question is what it is about: nothing there is answered, opened or
      // filed until it is.
      tree.mockResolvedValue(
        sidebar([{ ...ACCOUNT, folders: [{ ...INBOX, role: "trash" }, ARCHIVE] }]),
      );
      reading.mockImplementation(async (messageId: string) => ({
        ...details(messageId),
        placements: [
          { folderId: "1", folderName: "Trash", folderRole: "trash" as const },
        ],
      }));
      renderApp();
      fireEvent.click(await screen.findByText("About m-1"));
      await screen.findByRole("heading", { name: "About m-1" });
      fireEvent.click(screen.getByRole("button", { name: /for good/i }));
      const question = await screen.findByRole("alertdialog");

      for (const key of [
        { key: "c", code: "KeyC" },
        { key: "n", code: "KeyN" },
        { key: "r", code: "KeyR" },
        ARCHIVE_KEY,
        MOVE_KEY,
        { key: "?" },
        { key: ",", code: "Comma", metaKey: true },
      ])
        fireEvent.keyDown(window, key);
      await act(aWhile);

      expect(screen.getByRole("alertdialog")).toBe(question);
      expect(screen.queryByLabelText(/^subject$/i)).toBeNull();
      expect(screen.queryByRole("heading", { name: "Settings" })).toBeNull();
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(screen.queryByRole("menu")).toBeNull();
      expect(unreadFor).not.toHaveBeenCalled();
      expect(answering).not.toHaveBeenCalled();
      expect(archiving).not.toHaveBeenCalled();

      fireEvent.keyDown(question, { key: "Escape" });
      await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
      fireEvent.keyDown(window, { key: "n", code: "KeyN" });
      await waitFor(() => expect(unreadFor).toHaveBeenCalledTimes(1));
    });
  });

  describe("the flag of the message being read", () => {
    const FLAG_KEY = {
      key: "L",
      code: "KeyL",
      metaKey: true,
      shiftKey: true,
    };
    const M_1 = [{ messageId: "m-1", folderId: "1" }];

    async function openTheFirst() {
      reading.mockImplementation(async (messageId: string) =>
        details(messageId),
      );
      renderApp();
      fireEvent.click(await screen.findByText("About m-1"));
      await screen.findByRole("heading", { name: "About m-1" });
      (document.activeElement as HTMLElement | null)?.blur();
    }

    /** The subjects of the rows of the list that show a flag. */
    function flaggedRows() {
      return within(screen.getByRole("listbox"))
        .queryAllByRole("img", { name: "Flagged" })
        .map((flag) =>
          ["About m-1", "About m-2", "About m-3"].find((subject) =>
            flag.closest("[role=option]")?.textContent.includes(subject),
          ),
        );
    }

    it("is put on and taken off by the key, in the reader and on its row", async () => {
      await openTheFirst();
      expect(flaggedRows()).toEqual([]);

      fireEvent.keyDown(window, FLAG_KEY);

      expect(screen.getByRole("button", { name: "Unflag" })).toBeTruthy();
      expect(flaggedRows()).toEqual(["About m-1"]);
      expect(flagging).toHaveBeenLastCalledWith(M_1, true);

      fireEvent.keyDown(window, { ...FLAG_KEY, metaKey: false, ctrlKey: true });

      expect(screen.getByRole("button", { name: "Flag" })).toBeTruthy();
      expect(flaggedRows()).toEqual([]);
      expect(flagging).toHaveBeenLastCalledWith(M_1, false);
      expect(flagging).toHaveBeenCalledTimes(2);
    });

    it("is put on once by the key held down", async () => {
      await openTheFirst();

      fireEvent.keyDown(window, FLAG_KEY);
      fireEvent.keyDown(window, { ...FLAG_KEY, repeat: true });

      expect(flagging).toHaveBeenCalledTimes(1);
      expect(screen.getByRole("button", { name: "Unflag" })).toBeTruthy();
    });

    it("is left alone by the key where somebody types", async () => {
      await openTheFirst();
      const field = screen.getByPlaceholderText("Search mail");
      field.focus();

      fireEvent.keyDown(field, FLAG_KEY);

      expect(flagging).not.toHaveBeenCalled();
    });

    it("comes off again when it could not be written down", async () => {
      flagging.mockRejectedValue({
        code: "storageUnavailable",
        message: "",
        path: null,
      });
      await openTheFirst();

      fireEvent.click(screen.getByRole("button", { name: "Flag" }));
      expect(screen.getByRole("button", { name: "Unflag" })).toBeTruthy();

      expect(await screen.findByRole("button", { name: "Flag" })).toBeTruthy();
      expect(flaggedRows()).toEqual([]);
    });

    it("shows in the reader once it is put on from the row's menu", async () => {
      await openTheFirst();

      fireEvent.contextMenu(screen.getAllByText("About m-1")[0]);
      fireEvent.click(await screen.findByRole("menuitem", { name: "Flag" }));

      expect(
        await screen.findByRole("button", { name: "Unflag" }),
      ).toBeTruthy();
      expect(flagging).toHaveBeenCalledWith(M_1, true);
    });

    it("stays as it is when a flag comes off other messages", async () => {
      // Unflagging a conversation names every message it took the flag off, and it is one of them
      // whose flag, gone from its row, says the list has answered.
      window_.mockResolvedValue({
        rows: [
          { ...row("m-1", "1"), flagged: true },
          { ...row("m-2", "1"), conversationId: "c", othersFlagged: true },
          { ...row("m-3", "1"), flagged: true },
        ],
        total: 3,
        viewEpoch: "1",
        notAnswering: [],
      });
      unflagging.mockResolvedValue([{ messageId: "m-3", folderId: "1" }]);
      await openTheFirst();
      expect(flaggedRows()).toEqual(["About m-1", "About m-2", "About m-3"]);

      fireEvent.contextMenu(screen.getByText("About m-2"));
      fireEvent.click(await screen.findByRole("menuitem", { name: "Unflag" }));

      await waitFor(() => expect(flaggedRows()).toEqual(["About m-1"]));
      expect(screen.getByRole("button", { name: "Unflag" })).toBeTruthy();
    });

    it("stays as it was drawn on a message sliding out, whatever is pressed over the next", async () => {
      archiving.mockResolvedValue(true);
      await openTheFirst();
      fireEvent.keyDown(window, FLAG_KEY);

      fireEvent.click(theReadersArchive());
      // Kept hold of: it slides out in less than the next message may take to be drawn here.
      const layer = await waitFor(() => {
        const sliding = leaving();
        if (sliding === null) throw new Error("nothing is sliding out");
        return sliding;
      });
      await screen.findByRole("button", { name: "Flag" });

      const onItsWayOut = within(layer);
      expect(
        onItsWayOut.getByRole("button", { name: "Unflag", hidden: true }),
      ).toBeTruthy();
      expect(
        onItsWayOut.queryByRole("button", { name: "Flag", hidden: true }),
      ).toBeNull();
    });
  });

  it("opens nothing in a mailbox it has just come into", async () => {
    // Nothing is put in front of a person who has only come into a mailbox, and nothing is read
    // for them.
    renderApp();

    await screen.findByText("About m-1");
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(reading).not.toHaveBeenCalled();
    expect(marking).not.toHaveBeenCalled();
    expect(screen.getByText("Select a message to read it")).toBeTruthy();
  });

  it("comes back to the message left open in a mailbox", async () => {
    renderApp();

    fireEvent.click(await screen.findByText("About m-2"));
    await waitFor(() => expect(reading).toHaveBeenLastCalledWith("m-2"));

    fireEvent.click(await screen.findByRole("button", { name: /^archive/i }));
    await screen.findByText("About a-1");
    expect(screen.getByText("Select a message to read it")).toBeTruthy();
    const read = reading.mock.calls.length;

    fireEvent.click(screen.getByRole("button", { name: /^inbox/i }));
    await waitFor(() =>
      expect(
        screen
          .getByText("About m-2")
          .closest("[role=option]")
          ?.getAttribute("aria-selected"),
      ).toBe("true"),
    );
    expect(reading.mock.calls.length).toBeGreaterThan(read);
    expect(reading).toHaveBeenLastCalledWith("m-2");
    expect(marking).toHaveBeenCalledTimes(1);
  });

  it("leaves the reader alone when the mailbox already chosen is chosen again", async () => {
    // A search is showing, and the reader holds one of its answers. The mailbox under the search
    // pressed again is not somewhere new, and the message left open there before the search is
    // not what the person is reading.
    renderApp();
    fireEvent.click(await screen.findByText("About m-2"));
    await waitFor(() => expect(reading).toHaveBeenLastCalledWith("m-2"));

    fireEvent.change(screen.getByRole("searchbox", { name: "Search mail" }), {
      target: { value: "About" },
    });
    await waitFor(() =>
      expect(
        window_.mock.calls.some(([asked]) => asked.scope.kind === "looking"),
      ).toBe(true),
    );
    fireEvent.click(await screen.findByText("About m-1"));
    await waitFor(() => expect(reading).toHaveBeenLastCalledWith("m-1"));

    fireEvent.click(screen.getByRole("button", { name: /^inbox/i }));
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(reading).toHaveBeenLastCalledWith("m-1");
  });

  it("reads the counts again the moment a change is written down, and leaves the list", async () => {
    // The list already shows what the person did; the numbers beside the folders follow it at
    // once rather than waiting for a server.
    let asked = (_: unknown) => {};
    mailAsked.mockImplementation(async (handle) => {
      asked = handle as (change: unknown) => void;
      return () => {};
    });
    renderApp();
    await screen.findByText("About m-1");
    await waitFor(() => expect(mailAsked).toHaveBeenCalled());
    const counts = tree.mock.calls.length;
    const rows = window_.mock.calls.length;

    act(() => asked({ accountId: "acc-1" }));

    await waitFor(() => expect(tree.mock.calls.length).toBeGreaterThan(counts));
    expect(window_.mock.calls.length).toBe(rows);
  });

  it("brings the dot back the moment a message marked read is put back", async () => {
    // Marked the way the dot marks it, so the dot and the counts move in one frame. Marked from the
    // notice, the counts would follow the core's word while the dot waited for the write to land
    // and the list to read itself again.
    renderApp();

    fireEvent.click(await screen.findByText("About m-1"));
    await screen.findByText("Marked read");
    await waitFor(() =>
      expect(
        screen.getAllByRole("button", { name: "Mark as read" }),
      ).toHaveLength(1),
    );
    marking.mockImplementation(() => new Promise<number>(() => {}));

    fireEvent.click(screen.getByRole("button", { name: "Undo" }));

    await waitFor(() =>
      expect(marking).toHaveBeenLastCalledWith("m-1", "1", false),
    );
    expect(
      screen.getAllByRole("button", { name: "Mark as read" }),
    ).toHaveLength(2);
  });

  it("marks a message put back to unread once, whatever the list does after", async () => {
    // Handed to the list and left standing, it would be marked again by the list the next mailbox
    // draws -- a second instruction to the server, and the counts moved twice.
    renderApp();
    fireEvent.click(await screen.findByText("About m-1"));
    await screen.findByText("Marked read");
    marking.mockClear();

    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    await waitFor(() =>
      expect(marking).toHaveBeenCalledWith("m-1", "1", false),
    );
    fireEvent.click(screen.getByRole("button", { name: /^archive/i }));
    await screen.findByText("About a-1");
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(marking.mock.calls.filter(([, , read]) => !read)).toHaveLength(1);
  });

  it("reads the list again when a filing is taken back", async () => {
    // Carried out and read back before Undo was pressed, the row has already gone from the list's
    // own answer, and showing it again has nothing to show: only a fresh answer, with the way back
    // laid over it, brings the message back.
    deleting.mockResolvedValue(true);
    undoing.mockResolvedValue(true);
    renderApp();

    fireEvent.click(await screen.findByText("About m-1"));
    fireEvent.keyDown(screen.getByRole("listbox"), { key: "Delete" });
    await screen.findByText("Moved to the trash");
    const rows = window_.mock.calls.length;

    fireEvent.click(screen.getByRole("button", { name: "Undo" }));

    await waitFor(() => expect(undoing).toHaveBeenCalledWith("m-1", "1"));
    await waitFor(() =>
      expect(window_.mock.calls.length).toBeGreaterThan(rows),
    );
  });

  describe("what changed, after an update", () => {
    beforeEach(() => {
      changes.mockResolvedValue({
        version: "1.0.1",
        notes: { en: "Small fixes and improvements" },
      });
      reading.mockImplementation(async (messageId: string) =>
        details(messageId),
      );
    });

    /// It took a column of its own between the sidebar and the list, which pushed the list and
    /// the message aside, and its cross lay over its heading.
    it("stands where a message is read, in place of the line asking for one, beside the list", async () => {
      renderApp();

      expect(
        await screen.findByRole("heading", { name: "What changed in 1.0.1" }),
      ).toBeTruthy();
      expect(screen.getByText("Small fixes and improvements")).toBeTruthy();
      expect(await screen.findByText("About m-1")).toBeTruthy();
      expect(screen.queryByText("Select a message to read it")).toBeNull();
    });

    it("is closed by its cross, which marks it read and gives the pane back", async () => {
      renderApp();

      fireEvent.click(
        await screen.findByRole("button", {
          name: "Close the list of changes",
        }),
      );

      expect(changesRead).toHaveBeenCalledTimes(1);
      expect(
        screen.queryByRole("heading", { name: "What changed in 1.0.1" }),
      ).toBeNull();
      expect(await screen.findByText("Select a message to read it")).toBeTruthy();
    });

    it("gives way to a message opened from the list, which does not mark it read", async () => {
      renderApp();
      await screen.findByRole("heading", { name: "What changed in 1.0.1" });

      fireEvent.click(await screen.findByText("About m-1"));

      expect(
        await screen.findByRole("heading", { name: "About m-1" }),
      ).toBeTruthy();
      expect(
        screen.queryByRole("heading", { name: "What changed in 1.0.1" }),
      ).toBeNull();
      expect(changesRead).not.toHaveBeenCalled();
    });
  });

  describe("taking back by key", () => {
    const TRASH = {
      folderId: "3",
      name: "Trash",
      role: "trash" as const,
      total: 1,
      unread: 0,
      draftsHere: 0,
      canReceive: true,
      canBeChanged: false,
    };

    beforeEach(() => {
      undoing.mockReset();
      undoing.mockResolvedValue(true);
      emptying.mockReset();
      deleting.mockResolvedValue(true);
      reading.mockImplementation(async (messageId: string) =>
        details(messageId),
      );
    });

    /** Cmd+Z, as a person presses it: answers whether the system was left to take it. */
    function pressUndo(on: Element | Window) {
      return fireEvent.keyDown(on, { key: "z", code: "KeyZ", metaKey: true });
    }

    /** A moment for anything the press set going to land. */
    function settle() {
      return act(() => new Promise((resolve) => setTimeout(resolve, 20)));
    }

    /** Opens the panel for a new folder from the inbox in the sidebar, and answers with it. */
    async function openANewFoldersPanel() {
      const inbox = screen
        .getAllByRole("button", { name: /Inbox/ })
        .find((one) => one.closest("nav") !== null)!;
      fireEvent.contextMenu(inbox);
      fireEvent.click(
        await screen.findByRole("menuitem", {
          name: "New folder in this account…",
        }),
      );
      return screen.findByRole("dialog", { name: "New folder" });
    }

    /** Throws the first message away from the list, and waits for the next one to open. */
    async function throwTheFirstAway() {
      renderApp();
      fireEvent.click(await screen.findByText("About m-1"));
      await screen.findByRole("heading", { name: "About m-1" });
      fireEvent.keyDown(screen.getByRole("listbox"), { key: "Delete" });
      // To the trash, which the list asks for as not for good.
      await waitFor(() =>
        expect(deleting).toHaveBeenCalledWith("m-1", "1", false),
      );
      await screen.findByRole("heading", { name: "About m-2" });
      // Opened unread, and marked read for it: the notice says so now, in place of the one about
      // the message thrown away.
      await screen.findByText("Marked read");
    }

    it("takes back the message last thrown away, past the mark the next one got for being opened", async () => {
      await throwTheFirstAway();
      marking.mockClear();

      pressUndo(screen.getByRole("listbox"));

      await waitFor(() => expect(undoing).toHaveBeenCalledWith("m-1", "1"));
      expect(undoing).toHaveBeenCalledTimes(1);
      expect(marking).not.toHaveBeenCalled();
    });

    it.each([
      ["deleted", "Moved to the trash"],
      ["junked", "Moved to junk"],
    ] as const)("takes back a message a notification's button %s, as one put away here", async (what, said) => {
      // Pressed with the window behind everything else: by the time somebody comes to the window
      // and presses the key, the message has gone from the list like any other put away.
      let heard: (put: PutAwayFromANotice) => void = () => {};
      fromNotices.mockImplementation(async (handle) => {
        heard = handle;
        return () => {};
      });
      renderApp();
      await screen.findByText("About m-1");
      await waitFor(() => expect(fromNotices).toHaveBeenCalled());

      act(() => heard({ messageId: "m-1", folderId: "1", what }));

      await screen.findByText(said);
      await waitFor(() => expect(screen.queryByText("About m-1")).toBeNull());
      expect(deleting).not.toHaveBeenCalled();

      pressUndo(screen.getByRole("listbox"));

      await waitFor(() => expect(undoing).toHaveBeenCalledWith("m-1", "1"));
      expect(await screen.findByText("About m-1")).toBeTruthy();
    });

    it("leaves a message open from another folder where it is when a notification's button files its inbox copy", async () => {
      // One message can sit in two folders, and the button files the copy the notice named.
      let heard: (put: PutAwayFromANotice) => void = () => {};
      fromNotices.mockImplementation(async (handle) => {
        heard = handle;
        return () => {};
      });
      renderApp();
      fireEvent.click(await screen.findByText("About m-1"));
      await screen.findByRole("heading", { name: "About m-1" });
      await waitFor(() => expect(fromNotices).toHaveBeenCalled());

      act(() => heard({ messageId: "m-1", folderId: "2", what: "deleted" }));
      await settle();
      // Nothing slides out of the reader: the copy open here has not moved.
      expect(document.querySelector("[data-leaving]")).toBeNull();
      await act(() => new Promise((done) => setTimeout(done, 600)));

      expect(screen.getByRole("heading", { name: "About m-1" })).toBeTruthy();
      expect(screen.queryByRole("heading", { name: "About m-2" })).toBeNull();
    });

    it("says where the message went back to, which may be a folder nobody is looking at", async () => {
      await throwTheFirstAway();

      pressUndo(screen.getByRole("listbox"));

      expect(await screen.findByText("Moved back to Inbox")).toBeTruthy();
      // The line is the notice's while it speaks, and the corner with it.
      expect(screen.queryByText("Marked read")).toBeNull();
    });

    it("asks once when the key is pressed again after a screen opened while the answer was on its way", async () => {
      // The first answer lands in a line no longer in the tree. Asked a second time, the core found
      // nothing left to take back and the second line said the message could not be put back over
      // a list that had it back.
      await throwTheFirstAway();
      let answer: (takenBack: boolean) => void = () => {};
      undoing.mockImplementation(
        () => new Promise<boolean>((resolve) => (answer = resolve)),
      );
      pressUndo(screen.getByRole("listbox"));
      await waitFor(() => expect(undoing).toHaveBeenCalledTimes(1));

      fireEvent.click(screen.getByRole("button", { name: "Settings" }));
      await screen.findByRole("heading", { name: "Settings" });
      fireEvent.click(
        screen.getByRole("button", { name: "Close this screen" }),
      );
      await screen.findByRole("listbox");
      pressUndo(screen.getByRole("listbox"));
      await settle();
      // Nothing is raised while the answer is on its way: drawn, the line would offer the way back
      // to a message already being brought back.
      expect(screen.queryByText("Moved to the trash")).toBeNull();
      expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
      await act(async () => answer(true));
      await settle();

      expect(undoing).toHaveBeenCalledTimes(1);
      expect(screen.queryByText(/could not put the message back/)).toBeNull();
    });

    it("offers nothing again once a screen opened over the line saying where the message went has closed", async () => {
      await throwTheFirstAway();
      pressUndo(screen.getByRole("listbox"));
      await screen.findByText("Moved back to Inbox");

      // Opened while the line still speaks, the settings take the list and the line with them.
      fireEvent.click(screen.getByRole("button", { name: "Settings" }));
      await screen.findByRole("heading", { name: "Settings" });
      fireEvent.click(
        screen.getByRole("button", { name: "Close this screen" }),
      );
      await screen.findByRole("listbox");
      await settle();

      expect(screen.queryByText("Moved to the trash")).toBeNull();
      expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
      expect(undoing).toHaveBeenCalledTimes(1);
    });

    it("reads the list again once the message is back, as the button does", async () => {
      await throwTheFirstAway();
      const rows = window_.mock.calls.length;

      pressUndo(screen.getByRole("listbox"));

      await waitFor(() =>
        expect(window_.mock.calls.length).toBeGreaterThan(rows),
      );
    });

    it("asks once however often the key is pressed, and nothing once the message is back", async () => {
      let answer: (takenBack: boolean) => void = () => {};
      undoing.mockImplementation(
        () => new Promise<boolean>((resolve) => (answer = resolve)),
      );
      await throwTheFirstAway();
      const list = screen.getByRole("listbox");

      pressUndo(list);
      pressUndo(list);
      await act(async () => answer(true));
      pressUndo(list);
      await settle();

      expect(undoing).toHaveBeenCalledTimes(1);
    });

    it("says when the message cannot be brought back", async () => {
      undoing.mockResolvedValue(false);
      await throwTheFirstAway();

      pressUndo(screen.getByRole("listbox"));

      expect(
        await screen.findByText("Lyonoyl Mail could not put the message back"),
      ).toBeTruthy();
    });

    it("leaves the key to the field where somebody types", async () => {
      await throwTheFirstAway();
      const field = screen.getByPlaceholderText("Search mail");
      field.focus();

      const leftAlone = pressUndo(field);
      await settle();

      expect(leftAlone).toBe(true);
      expect(undoing).not.toHaveBeenCalled();
    });

    it("leaves the key to a screen in front of the list, and takes nothing back behind it", async () => {
      await throwTheFirstAway();
      fireEvent.keyDown(window, { code: "Comma", metaKey: true });
      await screen.findByRole("heading", { name: "Settings" });

      const leftAlone = pressUndo(window);
      await settle();

      expect(leftAlone).toBe(true);
      expect(undoing).not.toHaveBeenCalled();
    });

    it("takes nothing back under the list of keys", async () => {
      await throwTheFirstAway();
      fireEvent.keyDown(window, { key: "?" });
      const panel = await screen.findByRole("dialog");

      pressUndo(panel);
      await settle();

      expect(undoing).not.toHaveBeenCalled();
      expect(screen.getByRole("dialog")).toBe(panel);
    });

    it("acts on nothing behind a folder's panel, wherever the focus went under it", async () => {
      // A press can leave the focus on the document under a panel. A key the window heard then
      // would act on mail nobody sees: the message being read thrown away, the last one put back.
      await throwTheFirstAway();
      const panel = await openANewFoldersPanel();
      (document.activeElement as HTMLElement | null)?.blur();

      pressUndo(window);
      fireEvent.keyDown(window, {
        key: "Backspace",
        code: "Backspace",
        metaKey: true,
      });
      fireEvent.keyDown(window, { key: "c" });
      fireEvent.keyDown(window, { key: "?" });
      await settle();

      expect(undoing).not.toHaveBeenCalled();
      expect(deleting).toHaveBeenCalledTimes(1);
      expect(screen.queryByLabelText(/^subject$/i)).toBeNull();
      expect(screen.getAllByRole("dialog")).toEqual([panel]);
    });

    describe("Undo chosen from the menu bar", () => {
      /** The engine's own undo, which the menu's first Undo asked for. */
      let typingUndone = vi.fn(() => true);

      beforeEach(() => {
        typingUndone = vi.fn(() => true);
        Object.defineProperty(document, "execCommand", {
          configurable: true,
          value: typingUndone,
        });
      });

      afterEach(() => {
        Reflect.deleteProperty(document, "execCommand");
      });

      /** Undo chosen, as the core tells the window when it is. */
      async function chooseUndo() {
        await waitFor(() => expect(menuUndoes).toHaveBeenCalled());
        const chosen =
          menuUndoes.mock.calls[menuUndoes.mock.calls.length - 1][0];
        act(() => chosen());
        await settle();
      }

      /** What the menu was last told about whether its Undo does anything. */
      function offered() {
        const said = menuOffers.mock.calls;
        return said[said.length - 1]?.[0];
      }

      /** Whether the engine says there is typing to undo, as the test says. */
      function typingToUndo(answer: boolean) {
        Object.defineProperty(document, "queryCommandEnabled", {
          configurable: true,
          value: vi.fn(() => answer),
        });
      }

      /** The window's answer to whether it is the one in front, where a test changes it. */
      let inFront: ReturnType<typeof vi.spyOn> | null = null;

      afterEach(() => {
        Reflect.deleteProperty(document, "queryCommandEnabled");
        inFront?.mockRestore();
        inFront = null;
      });

      it("is greyed out while there is nothing to take back", async () => {
        renderApp();
        await screen.findByRole("listbox");
        await settle();

        expect(offered()).toBe(false);
      });

      it("is offered once a message is put away, and greyed out once it is back", async () => {
        await throwTheFirstAway();
        await waitFor(() => expect(offered()).toBe(true));

        pressUndo(screen.getByRole("listbox"));

        await waitFor(() => expect(undoing).toHaveBeenCalledTimes(1));
        await waitFor(() => expect(offered()).toBe(false));
      });

      it("is offered in a field only once there is typing to undo", async () => {
        typingToUndo(false);
        renderApp();
        const search = await screen.findByPlaceholderText("Search mail");
        search.focus();
        await waitFor(() => expect(offered()).toBe(false));

        typingToUndo(true);
        fireEvent.input(search, { target: { value: "a" } });

        await waitFor(() => expect(offered()).toBe(true));
      });

      it("is greyed out under a folder's panel, wherever the focus went under it", async () => {
        await throwTheFirstAway();
        await waitFor(() => expect(offered()).toBe(true));

        const panel = await openANewFoldersPanel();
        // Out of the panel's field, where Undo is the field's own typing undone.
        act(() => (document.activeElement as HTMLElement | null)?.blur());
        await settle();

        expect(offered()).toBe(false);
        expect(screen.getAllByRole("dialog")).toEqual([panel]);
      });

      it("is greyed out under the list of keys, where it does nothing", async () => {
        await throwTheFirstAway();
        await waitFor(() => expect(offered()).toBe(true));

        fireEvent.keyDown(window, { key: "?" });

        await screen.findByRole("dialog", { name: "Keyboard shortcuts" });
        await waitFor(() => expect(offered()).toBe(false));
      });

      it("tells the menu only of a change", async () => {
        await throwTheFirstAway();
        await settle();

        const said = menuOffers.mock.calls.map(([one]) => one);
        expect(said.length).toBeGreaterThan(0);
        expect(said.some((one, at) => at > 0 && one === said[at - 1])).toBe(
          false,
        );
      });

      it("tells the menu only of a change when its effects run twice, as they do while developing", async () => {
        render(
          <StrictMode>
            <I18nProvider initial="en">
              <App />
            </I18nProvider>
          </StrictMode>,
        );
        await screen.findByRole("listbox");
        await settle();

        const said = menuOffers.mock.calls.map(([one]) => one);
        expect(said.length).toBeGreaterThan(0);
        expect(said.some((one, at) => at > 0 && one === said[at - 1])).toBe(
          false,
        );
      });

      it("reads the typing again once the edit is over, when the engine counts it", async () => {
        // Measured on the engine: a paste reads inside its own input event as nothing to undo, and
        // as something to undo once the event, and what runs straight after it, are over.
        typingToUndo(false);
        renderApp();
        await screen.findByRole("listbox");
        await settle();
        const search = screen.getByPlaceholderText("Search mail");
        search.focus();
        await waitFor(() => expect(document.activeElement).toBe(search));
        search.addEventListener("input", () =>
          queueMicrotask(() => typingToUndo(true)),
        );

        // An edit the box's own handler does not see, so the search runs nothing and the field
        // keeps the focus: what is read is the engine's answer, inside the event and after it.
        fireEvent.input(search);

        await waitFor(() => expect(offered()).toBe(true));
      });

      it("goes by the field rather than the message put away, and by the message once the focus leaves it", async () => {
        typingToUndo(false);
        await throwTheFirstAway();
        const search = screen.getByPlaceholderText("Search mail");

        search.focus();
        await waitFor(() => expect(offered()).toBe(false));

        search.blur();
        await waitFor(() => expect(offered()).toBe(true));
      });

      it("goes by the typing rather than the message put away with a screen in front", async () => {
        // Chosen there, it undoes the window's last typing and takes nothing back.
        typingToUndo(false);
        await throwTheFirstAway();
        await waitFor(() => expect(offered()).toBe(true));

        fireEvent.keyDown(window, { code: "Comma", metaKey: true });
        await screen.findByRole("heading", { name: "Settings" });
        await waitFor(() => expect(offered()).toBe(false));

        typingToUndo(true);
        screen.getByRole("button", { name: "Close this screen" }).focus();
        await waitFor(() => expect(offered()).toBe(true));
      });

      it("is greyed out while the window is not the one in front, where the menu hears nothing for it", async () => {
        await throwTheFirstAway();
        await waitFor(() => expect(offered()).toBe(true));
        inFront = vi.spyOn(document, "hasFocus");

        inFront.mockReturnValue(false);
        fireEvent.blur(window);
        await waitFor(() => expect(offered()).toBe(false));

        inFront.mockReturnValue(true);
        fireEvent.focus(window);
        await waitFor(() => expect(offered()).toBe(true));
      });

      it("is greyed out once there is no list for a message to come back into", async () => {
        // The notice answers the key, and with no account left there is no notice.
        vi.mocked(client.getAccountSettings).mockResolvedValue(USER_SETTINGS);
        vi.mocked(client.removeAccount).mockResolvedValue();
        await throwTheFirstAway();
        await waitFor(() => expect(offered()).toBe(true));

        fireEvent.click(screen.getByRole("button", { name: "Settings" }));
        fireEvent.click(
          await screen.findByRole("button", { name: "Edit User" }),
        );
        fireEvent.click(
          await screen.findByRole("button", { name: "Remove this account" }),
        );
        fireEvent.change(
          await screen.findByLabelText("To confirm, type user@example.com"),
          { target: { value: "user@example.com" } },
        );
        fireEvent.click(screen.getByRole("button", { name: "Remove" }));
        // The last account gone, the window has nothing left to show but the way to add one.
        expect(
          await screen.findByText(/connect your first mailbox/i),
        ).toBeTruthy();
        // Read afresh: the field the question had the focus in went with it, and a field taken
        // out of the page says nothing as it goes. Settled before the menu is asked, which was
        // told "no" last, while the settings stood in front.
        screen
          .getByRole("button", { name: "Connect an email account" })
          .focus();
        await settle();

        expect(offered()).toBe(false);
      });

      it("takes back the last message put away, as the key does", async () => {
        await throwTheFirstAway();

        await chooseUndo();

        await waitFor(() => expect(undoing).toHaveBeenCalledWith("m-1", "1"));
        expect(undoing).toHaveBeenCalledTimes(1);
        expect(typingUndone).not.toHaveBeenCalled();
      });

      it("gives a field somebody types in its own undo, and takes nothing back", async () => {
        await throwTheFirstAway();
        screen.getByPlaceholderText("Search mail").focus();

        await chooseUndo();

        expect(typingUndone).toHaveBeenCalledWith("undo");
        expect(undoing).not.toHaveBeenCalled();
      });

      it("undoes the window's last typing with a screen in front of the list, and takes nothing back behind it", async () => {
        await throwTheFirstAway();
        fireEvent.keyDown(window, { code: "Comma", metaKey: true });
        await screen.findByRole("heading", { name: "Settings" });
        (document.activeElement as HTMLElement | null)?.blur();

        await chooseUndo();

        expect(typingUndone).toHaveBeenCalledWith("undo");
        expect(undoing).not.toHaveBeenCalled();
      });

      it("does nothing under the list of keys", async () => {
        await throwTheFirstAway();
        fireEvent.keyDown(window, { key: "?" });
        await screen.findByRole("dialog");

        await chooseUndo();

        expect(typingUndone).not.toHaveBeenCalled();
        expect(undoing).not.toHaveBeenCalled();
      });

      it("asks once when the key and the menu answer the same press", async () => {
        // The window takes the key where nobody types, so the menu never hears that press; and the
        // menu heard once is one take back, not a second on top of the key's.
        await throwTheFirstAway();
        const list = screen.getByRole("listbox");

        const leftAlone = pressUndo(list);
        await chooseUndo();

        expect(leftAlone).toBe(false);
        expect(undoing).toHaveBeenCalledTimes(1);
      });
    });

    it("keeps the key from the system where nothing has been put away, and asks nothing", async () => {
      // Left to the system, the key undoes what was last typed into a field that no longer has the
      // focus, the search box behind the list.
      renderApp();
      await screen.findByText("About m-1");

      const leftAlone = pressUndo(window);
      await settle();

      expect(leftAlone).toBe(false);
      expect(undoing).not.toHaveBeenCalled();
    });

    it("says emptying the trash cannot be undone, rather than bringing back what went before it", async () => {
      emptying.mockResolvedValue([{ messageId: "t-1", folderId: "3" }]);
      trashCount.mockResolvedValue(1);
      tree.mockResolvedValue(
        sidebar([{ ...ACCOUNT, folders: [INBOX, ARCHIVE, TRASH] }]),
      );
      window_.mockImplementation(async (request) => {
        const folder =
          request.scope.kind === "folder" ? request.scope.folderId : "1";
        const rows =
          folder === "3"
            ? [row("t-1", "3")]
            : [row("m-1", "1"), row("m-2", "1")];
        return { rows, total: rows.length, viewEpoch: "1", notAnswering: [] };
      });
      await throwTheFirstAway();
      // The corner is the notice's while it speaks, and the trash offers to be emptied only once it
      // has finished: put back to unread, the message it is about takes it away.
      fireEvent.click(screen.getByRole("button", { name: "Undo" }));
      fireEvent.click(screen.getByRole("button", { name: /^trash/i }));
      fireEvent.click(
        await screen.findByRole("button", { name: "Empty the trash" }),
      );
      fireEvent.click(
        screen.getByRole("button", { name: "Delete them for good" }),
      );
      await waitFor(() => expect(emptying).toHaveBeenCalledWith("3"));

      pressUndo(window);

      expect(
        await screen.findByText("Emptying the trash cannot be undone"),
      ).toBeTruthy();
      expect(undoing).not.toHaveBeenCalled();
    });
  });

  describe("emptying the trash", () => {
    afterEach(() => {
      vi.useRealTimers();
    });

    /**
     * Lets the notice about what was filed run its course: a second at a time, since each second of
     * its countdown is set going by the one before, and then its way off the screen.
     */
    async function theNoticeRunsOut() {
      for (let passed = 0; passed <= NOTICE_MS / 1000; passed += 1) {
        await act(() => vi.advanceTimersByTimeAsync(1000));
      }
    }

    it("takes what it threw away out of the list at once, rather than drawing it faint until the server answers", async () => {
      // A server answers for each message in its own time -- seconds each, on some -- and until it
      // has, the index keeps the rows on their way out. To the person, the trash is empty at once.
      const trash = { ...INBOX, folderId: "3", name: "Trash", role: "trash" as const };
      tree.mockResolvedValue(sidebar([{ ...ACCOUNT, folders: [INBOX, trash] }]));
      const thrown = ["t-1", "t-2", "t-3"].map((messageId) => ({
        messageId,
        folderId: "3",
      }));
      let emptied = false;
      emptying.mockImplementation(async () => {
        emptied = true;
        return thrown;
      });
      trashCount.mockImplementation(async () => (emptied ? 0 : 3));
      window_.mockImplementation(async (request) => {
        const inTrash =
          request.scope.kind === "folder" && request.scope.folderId === "3";
        const rows = inTrash
          ? thrown.map(({ messageId }) => ({
              ...row(messageId, "3"),
              leaving: emptied,
            }))
          : [row("m-1", "1")];
        return { rows, total: rows.length, viewEpoch: "1", notAnswering: [] };
      });
      renderApp();
      fireEvent.click(await screen.findByRole("button", { name: /^trash/i }));
      expect(await screen.findByText("About t-1")).toBeTruthy();

      fireEvent.click(
        await screen.findByRole("button", { name: "Empty the trash" }),
      );
      fireEvent.click(
        screen.getByRole("button", { name: "Delete them for good" }),
      );

      expect(
        await screen.findByText("3 messages deleted for good"),
      ).toBeTruthy();
      // Empty, which the list says only once it holds nothing: not a moment between two reads.
      expect(await screen.findByText("This folder is empty")).toBeTruthy();
      expect(screen.queryAllByText(/^About t-/)).toHaveLength(0);
    });

    it("takes it out of the pages the list had not read yet as well", async () => {
      // A hundred and fifty in the trash, and the list has read the first page when it is emptied:
      // the rest goes as it is read, rather than drawn faint until the server has answered for it.
      const trash = { ...INBOX, folderId: "3", name: "Trash", role: "trash" as const };
      tree.mockResolvedValue(sidebar([{ ...ACCOUNT, folders: [INBOX, trash] }]));
      const thrown = Array.from({ length: 150 }, (_, at) => ({
        messageId: `t-${at + 1}`,
        folderId: "3",
      }));
      let emptied = false;
      emptying.mockImplementation(async () => {
        emptied = true;
        return thrown;
      });
      trashCount.mockImplementation(async () => (emptied ? 0 : 150));
      window_.mockImplementation(async (request) => {
        const inTrash =
          request.scope.kind === "folder" && request.scope.folderId === "3";
        const all = inTrash
          ? thrown.map(({ messageId }) => ({
              ...row(messageId, "3"),
              leaving: emptied,
            }))
          : [row("m-1", "1")];
        return {
          rows: all.slice(request.offset, request.offset + request.limit),
          total: all.length,
          viewEpoch: "1",
          notAnswering: [],
        };
      });
      renderApp();
      fireEvent.click(await screen.findByRole("button", { name: /^trash/i }));
      expect(await screen.findByText("About t-1")).toBeTruthy();

      fireEvent.click(
        await screen.findByRole("button", { name: "Empty the trash" }),
      );
      fireEvent.click(
        screen.getByRole("button", { name: "Delete them for good" }),
      );

      expect(
        await screen.findByText("150 messages deleted for good"),
      ).toBeTruthy();
      expect(await screen.findByText("This folder is empty")).toBeTruthy();
      expect(window_).toHaveBeenCalledWith(
        expect.objectContaining({
          scope: { kind: "folder", folderId: "3" },
          offset: 100,
        }),
      );
      expect(screen.queryAllByText(/^About t-/)).toHaveLength(0);
    });

    it("shows none of it in the trash opened again once its notice has gone, the server still at work", async () => {
      // The notice goes in seconds, and a server can take longer: the trash opened again then is a
      // new list, which reads every row still on its way out.
      vi.useFakeTimers({ shouldAdvanceTime: true });
      const trash = { ...INBOX, folderId: "3", name: "Trash", role: "trash" as const };
      tree.mockResolvedValue(sidebar([{ ...ACCOUNT, folders: [INBOX, trash] }]));
      const thrown = ["t-1", "t-2", "t-3"].map((messageId) => ({
        messageId,
        folderId: "3",
      }));
      let emptied = false;
      emptying.mockImplementation(async () => {
        emptied = true;
        return thrown;
      });
      trashCount.mockImplementation(async () => (emptied ? 0 : 3));
      window_.mockImplementation(async (request) => {
        const inTrash =
          request.scope.kind === "folder" && request.scope.folderId === "3";
        const rows = inTrash
          ? thrown.map(({ messageId }) => ({
              ...row(messageId, "3"),
              leaving: emptied,
            }))
          : [row("m-1", "1")];
        return { rows, total: rows.length, viewEpoch: "1", notAnswering: [] };
      });
      renderApp();
      fireEvent.click(await screen.findByRole("button", { name: /^trash/i }));
      expect(await screen.findByText("About t-1")).toBeTruthy();
      fireEvent.click(
        await screen.findByRole("button", { name: "Empty the trash" }),
      );
      fireEvent.click(
        screen.getByRole("button", { name: "Delete them for good" }),
      );
      expect(await screen.findByText("This folder is empty")).toBeTruthy();
      await theNoticeRunsOut();
      expect(screen.queryByText("3 messages deleted for good")).toBeNull();

      fireEvent.click(screen.getByRole("button", { name: /^inbox/i }));
      expect(await screen.findByText("About m-1")).toBeTruthy();
      fireEvent.click(screen.getByRole("button", { name: /^trash/i }));

      expect(await screen.findByText("This folder is empty")).toBeTruthy();
      expect(screen.queryAllByText(/^About t-/)).toHaveLength(0);
    });
  });

  describe("several messages selected in the list", () => {
    /** What a click adds a row with on the system the tests run on: Cmd on macOS, Ctrl elsewhere. */
    const ADDING =
      systemHere() === "mac" ? { metaKey: true } : { ctrlKey: true };
    const BOTH = [
      { messageId: "m-1", folderId: "1" },
      { messageId: "m-2", folderId: "1" },
    ];

    beforeEach(() => {
      archivingMany.mockReset();
      // A press answers with what it filed: here, every message it was given.
      archivingMany.mockImplementation(async (chosen) => chosen);
      undoingMany.mockReset();
      undoingMany.mockImplementation(async (chosen) => chosen);
    });

    it("stands where a message is read, beside the list, and files them all with one press", async () => {
      reading.mockImplementation(async (messageId: string) =>
        details(messageId),
      );
      renderApp();
      fireEvent.click(await screen.findByText("About m-1"));
      await screen.findByRole("heading", { name: "About m-1" });

      fireEvent.click(screen.getByText("About m-2"), ADDING);

      expect(
        await screen.findByRole("heading", { name: "2 messages selected" }),
      ).toBeTruthy();
      expect(screen.queryByRole("heading", { name: "About m-1" })).toBeNull();
      expect(screen.getByRole("listbox")).toBeTruthy();

      fireEvent.click(theReadersArchive());

      await waitFor(() => expect(archivingMany).toHaveBeenCalledWith(BOTH));
      expect(
        await screen.findByText("2 messages moved to the archive"),
      ).toBeTruthy();
      await waitFor(() =>
        expect(
          screen.queryByRole("heading", { name: "2 messages selected" }),
        ).toBeNull(),
      );
      await waitFor(() => expect(screen.queryByText("About m-2")).toBeNull());
    });

    it("flags them all by the key of a flag, and takes the flags off by the same key", async () => {
      reading.mockImplementation(async (messageId: string) =>
        details(messageId),
      );
      renderApp();
      fireEvent.click(await screen.findByText("About m-1"));
      await screen.findByRole("heading", { name: "About m-1" });
      fireEvent.click(screen.getByText("About m-2"), ADDING);
      await screen.findByRole("heading", { name: "2 messages selected" });
      const press = () =>
        act(async () => {
          fireEvent.keyDown(window, {
            key: "L",
            code: "KeyL",
            metaKey: true,
            shiftKey: true,
          });
        });

      await press();
      expect(flagging).toHaveBeenLastCalledWith(BOTH, true);
      expect(screen.getByRole("button", { name: "Unflag" })).toBeTruthy();

      await press();
      expect(flagging).toHaveBeenLastCalledWith(BOTH, false);
      expect(screen.getByRole("button", { name: "Flag" })).toBeTruthy();
    });

    it("moves them all to junk by the key for junk, as one press", async () => {
      tree.mockResolvedValue(
        sidebar([{ ...ACCOUNT, folders: [INBOX, ARCHIVE, JUNK] }]),
      );
      reading.mockImplementation(async (messageId: string) =>
        details(messageId),
      );
      renderApp();
      fireEvent.click(await screen.findByText("About m-1"));
      await screen.findByRole("heading", { name: "About m-1" });
      fireEvent.click(screen.getByText("About m-2"), ADDING);
      await screen.findByRole("heading", { name: "2 messages selected" });

      await act(async () => {
        fireEvent.keyDown(window, JUNK_KEY);
      });

      expect(junking).toHaveBeenCalledTimes(1);
      expect(junking).toHaveBeenCalledWith(BOTH, true);
      expect(await screen.findByText("2 messages moved to junk")).toBeTruthy();
    });

    it("takes the whole press back with Cmd+Z, as one", async () => {
      reading.mockImplementation(async (messageId: string) =>
        details(messageId),
      );
      renderApp();
      fireEvent.click(await screen.findByText("About m-1"));
      await screen.findByRole("heading", { name: "About m-1" });
      fireEvent.click(screen.getByText("About m-2"), ADDING);
      await screen.findByRole("heading", { name: "2 messages selected" });
      fireEvent.click(theReadersArchive());
      await screen.findByText("2 messages moved to the archive");

      fireEvent.keyDown(window, { key: "z", code: "KeyZ", metaKey: true });

      await waitFor(() => expect(undoingMany).toHaveBeenCalledWith(BOTH));
      expect(undoing).not.toHaveBeenCalled();
      expect(await screen.findByText("About m-2")).toBeTruthy();
    });

    it("says how many of a press could not be put back, and shows the rest back in the list", async () => {
      // The line is held by the window: forgotten as soon as anything comes back, the sentence
      // about the one that did not would be drawn on nothing.
      undoingMany.mockResolvedValue([BOTH[1]!]);
      reading.mockImplementation(async (messageId: string) =>
        details(messageId),
      );
      renderApp();
      fireEvent.click(await screen.findByText("About m-1"));
      await screen.findByRole("heading", { name: "About m-1" });
      fireEvent.click(screen.getByText("About m-2"), ADDING);
      await screen.findByRole("heading", { name: "2 messages selected" });
      fireEvent.click(theReadersArchive());
      await screen.findByText("2 messages moved to the archive");

      fireEvent.click(screen.getByRole("button", { name: "Undo" }));

      expect(
        await screen.findByText("Lyonoyl Mail could not put 1 message back"),
      ).toBeTruthy();
      expect(await screen.findByText("About m-2")).toBeTruthy();
    });

    it("is gone once a screen stands over the list, and the list comes back with nothing selected", async () => {
      reading.mockImplementation(async (messageId: string) =>
        details(messageId),
      );
      renderApp();
      fireEvent.click(await screen.findByText("About m-1"));
      await screen.findByRole("heading", { name: "About m-1" });
      fireEvent.click(screen.getByText("About m-2"), ADDING);
      await screen.findByRole("heading", { name: "2 messages selected" });

      fireEvent.keyDown(window, { key: ",", code: "Comma", metaKey: true });
      await waitFor(() =>
        expect(
          screen.queryByRole("heading", { name: "2 messages selected" }),
        ).toBeNull(),
      );
      fireEvent.keyDown(window, { key: "Escape" });

      await screen.findByText("About m-2");
      expect(
        screen.queryByRole("heading", { name: "2 messages selected" }),
      ).toBeNull();
    });
  });
});

describe("App, unread mail alone", () => {
  /** What the list asked the core for last. */
  function askedLast() {
    return window_.mock.calls[window_.mock.calls.length - 1]?.[0];
  }

  /** One account, with its inbox open. */
  async function inTheInbox() {
    overview.mockResolvedValue(ONE_ACCOUNT);
    renderApp();
    await waitFor(() =>
      expect(askedLast()).toMatchObject({
        scope: { kind: "folder", folderId: "1" },
        unreadOnly: false,
      }),
    );
  }

  /** The control at the foot of the list, found by what pressing it does. */
  function theControl(name: "Show only unread messages" | "Show all messages") {
    return screen.findByRole("button", { name });
  }

  it("shows unread mail alone from the foot of the list, and all of it again", async () => {
    await inTheInbox();

    fireEvent.click(await theControl("Show only unread messages"));
    await waitFor(() =>
      expect(askedLast()).toMatchObject({
        scope: { kind: "folder", folderId: "1" },
        unreadOnly: true,
      }),
    );

    fireEvent.click(await theControl("Show all messages"));
    await waitFor(() =>
      expect(askedLast()).toMatchObject({
        scope: { kind: "folder", folderId: "1" },
        unreadOnly: false,
      }),
    );
    expect(await theControl("Show only unread messages")).toBeTruthy();
  });

  it("says there is nothing unread in a folder with nothing unread", async () => {
    await inTheInbox();
    expect(await screen.findByText("This folder is empty")).toBeTruthy();

    fireEvent.click(await theControl("Show only unread messages"));

    expect(await screen.findByText("Nothing unread here")).toBeTruthy();
    expect(screen.queryByText("This folder is empty")).toBeNull();
  });

  it("goes on showing unread mail alone in the next folder opened", async () => {
    tree.mockResolvedValue(
      sidebar([
        {
          ...ACCOUNT,
          folders: [
            INBOX,
            {
              ...INBOX,
              folderId: "5",
              name: "Projects",
              role: "custom",
              canBeChanged: true,
            },
          ],
        },
      ]),
    );
    await inTheInbox();

    fireEvent.click(await theControl("Show only unread messages"));
    fireEvent.click(await screen.findByRole("button", { name: /^projects/i }));

    await waitFor(() =>
      expect(askedLast()).toMatchObject({
        scope: { kind: "folder", folderId: "5" },
        unreadOnly: true,
      }),
    );
    expect(await theControl("Show all messages")).toBeTruthy();
  });

  it("looks through unread mail alone while unread mail alone is shown", async () => {
    await inTheInbox();
    fireEvent.click(await theControl("Show only unread messages"));

    fireEvent.change(screen.getByRole("searchbox", { name: "Search mail" }), {
      target: { value: "quarter" },
    });

    await waitFor(() =>
      expect(askedLast()).toMatchObject({
        scope: { kind: "looking", typed: "quarter" },
        unreadOnly: true,
      }),
    );
  });

  it("shows unread mail alone when Only Unread Messages is chosen in the View menu, and checks it there", async () => {
    await inTheInbox();
    await waitFor(() => expect(menuAsksForUnread).toHaveBeenCalled());
    await waitFor(() => expect(menuChecks).toHaveBeenLastCalledWith(false, true));

    const chosen =
      menuAsksForUnread.mock.calls[menuAsksForUnread.mock.calls.length - 1][0];
    act(() => chosen());

    await waitFor(() =>
      expect(askedLast()).toMatchObject({
        scope: { kind: "folder", folderId: "1" },
        unreadOnly: true,
      }),
    );
    expect(menuChecks).toHaveBeenLastCalledWith(true, true);
    expect(await theControl("Show all messages")).toBeTruthy();
  });

  it("greys Only Unread Messages while the list of keys covers the list, and offers it again after", async () => {
    await inTheInbox();
    await waitFor(() => expect(menuChecks).toHaveBeenLastCalledWith(false, true));

    fireEvent.keyDown(window, { key: "?" });
    const panel = await screen.findByRole("dialog");
    await waitFor(() => expect(menuChecks).toHaveBeenLastCalledWith(false, false));

    fireEvent.keyDown(panel, { key: "Escape", bubbles: true });
    await waitFor(() => expect(menuChecks).toHaveBeenLastCalledWith(false, true));
  });

  it("greys Only Unread Messages while writing stands in front of the list", async () => {
    await inTheInbox();
    await waitFor(() => expect(menuChecks).toHaveBeenLastCalledWith(false, true));

    fireEvent.keyDown(window, { key: "c" });

    await waitFor(() => expect(menuChecks).toHaveBeenLastCalledWith(false, false));
    expect(screen.queryByRole("button", { name: "Show only unread messages" })).toBeNull();
  });

  it("offers no control over mail where there is no account to show it from", async () => {
    renderApp();
    expect(await screen.findByText("Connect your first mailbox")).toBeTruthy();
    await act(async () => {});

    expect(screen.queryByRole("button", { name: "Show only unread messages" })).toBeNull();
    // Nor the menu's item, which ends greyed, as the menu bar starts it, whatever the window drew
    // before it knew there was no account.
    expect(menuChecks.mock.lastCall ?? [false, false]).toEqual([false, false]);
  });

  /** A message in the trash, read or not. */
  function inTheTrash(messageId: string, unread: boolean) {
    return {
      inConversation: 1,
      conversationId: null,
      messageId,
      folderId: "3",
      stopped: null,
      subject: `About ${messageId}`,
      sender: "zeta@example.com",
      preview: null,
      receivedAt: 1_700_000_000,
      unread,
      flagged: false,
      othersFlagged: false,
      leaving: false,
      arriving: false,
    };
  }

  it("names the whole trash in its offer while unread mail alone is shown, since emptying takes the read mail too", async () => {
    const trash = { ...INBOX, folderId: "3", name: "Trash", role: "trash" as const };
    tree.mockResolvedValue(sidebar([{ ...ACCOUNT, folders: [INBOX, trash] }]));
    // Two messages in the trash, one of them unread: emptying it takes both, and the core counts
    // both whatever the list shows.
    trashCount.mockResolvedValue(2);
    window_.mockImplementation(async (request) => {
      const inTrash = request.scope.kind === "folder" && request.scope.folderId === "3";
      const rows = !inTrash
        ? []
        : request.unreadOnly
          ? [inTheTrash("t-2", true)]
          : [inTheTrash("t-1", false), inTheTrash("t-2", true)];
      return { rows, total: rows.length, viewEpoch: "1", notAnswering: [] };
    });
    await inTheInbox();
    fireEvent.click(await screen.findByRole("button", { name: /^trash/i }));
    expect(await screen.findByText("The trash holds 2 messages")).toBeTruthy();

    fireEvent.click(await theControl("Show only unread messages"));
    await waitFor(() =>
      expect(window_).toHaveBeenCalledWith(
        expect.objectContaining({
          scope: { kind: "folder", folderId: "3" },
          unreadOnly: true,
        }),
      ),
    );
    // A moment for the list to say how many it holds now, which is one, and the trash to be counted.
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(screen.getByText("The trash holds 2 messages")).toBeTruthy();
    expect(screen.queryByText("The trash holds one message")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Empty the trash" }));
    expect(
      screen.getByText("Delete 2 messages for good? There is no way back"),
    ).toBeTruthy();
  });

  it("takes the offer away once the trash is emptied, though nothing unread was in it before or after", async () => {
    const trash = { ...INBOX, folderId: "3", name: "Trash", role: "trash" as const };
    tree.mockResolvedValue(sidebar([{ ...ACCOUNT, folders: [INBOX, trash] }]));
    // Two read messages in the trash, until it is emptied: the list under the filter holds none
    // either way, and only its reading itself again says the trash has changed.
    let emptied = false;
    emptying.mockImplementation(async () => {
      emptied = true;
      return [
        { messageId: "t-1", folderId: "3" },
        { messageId: "t-2", folderId: "3" },
      ];
    });
    trashCount.mockImplementation(async () => (emptied ? 0 : 2));
    window_.mockImplementation(async (request) => {
      const inTrash = request.scope.kind === "folder" && request.scope.folderId === "3";
      const rows =
        !inTrash || emptied || request.unreadOnly
          ? []
          : [inTheTrash("t-1", false), inTheTrash("t-2", false)];
      return { rows, total: rows.length, viewEpoch: "1", notAnswering: [] };
    });
    await inTheInbox();
    fireEvent.click(await screen.findByRole("button", { name: /^trash/i }));
    fireEvent.click(await theControl("Show only unread messages"));
    expect(await screen.findByText("The trash holds 2 messages")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Empty the trash" }));
    fireEvent.click(screen.getByRole("button", { name: "Delete them for good" }));

    await waitFor(() => expect(emptying).toHaveBeenCalledWith("3"));
    await waitFor(() => expect(screen.queryByText(/^The trash holds/)).toBeNull());
    expect(screen.queryByRole("button", { name: "Empty the trash" })).toBeNull();
  });

  it("makes no offer to empty the trash over a search, which shows something other than the trash", async () => {
    const trash = { ...INBOX, folderId: "3", name: "Trash", role: "trash" as const };
    tree.mockResolvedValue(sidebar([{ ...ACCOUNT, folders: [INBOX, trash] }]));
    // The trash holds two; a search finds one of them, among all mail.
    trashCount.mockResolvedValue(2);
    window_.mockImplementation(async (request) => {
      const rows =
        request.scope.kind === "looking"
          ? [inTheTrash("t-1", false)]
          : request.scope.kind === "folder" && request.scope.folderId === "3"
            ? [inTheTrash("t-1", false), inTheTrash("t-2", false)]
            : [];
      return { rows, total: rows.length, viewEpoch: "1", notAnswering: [] };
    });
    await inTheInbox();
    fireEvent.click(await screen.findByRole("button", { name: /^trash/i }));
    expect(await screen.findByText("The trash holds 2 messages")).toBeTruthy();
    const search = screen.getByRole("searchbox", { name: "Search mail" });

    fireEvent.change(search, { target: { value: "about" } });
    await waitFor(() => expect(askedLast()).toMatchObject({ scope: { kind: "looking" } }));
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)));

    expect(screen.queryByText(/^The trash holds/)).toBeNull();
    expect(screen.queryByRole("button", { name: "Empty the trash" })).toBeNull();

    fireEvent.change(search, { target: { value: "" } });
    expect(await screen.findByText("The trash holds 2 messages")).toBeTruthy();
  });

  it("says nothing in the reading pane beside a folder of read mail with nothing unread, where the list says it once", async () => {
    // "Nothing here to read" beside a folder full of read mail is one reading of two, and false;
    // the list's own line said again beside it reads as the window drawing one line twice.
    window_.mockImplementation(async (request) => {
      const rows = request.unreadOnly ? [] : [{ ...inTheTrash("r-1", false), folderId: "1" }];
      return { rows, total: rows.length, viewEpoch: "1", notAnswering: [] };
    });
    await inTheInbox();
    expect(await screen.findByText("Select a message to read it")).toBeTruthy();

    fireEvent.click(await theControl("Show only unread messages"));

    expect(await screen.findByText("Nothing unread here")).toBeTruthy();
    expect(screen.getAllByText("Nothing unread here")).toHaveLength(1);
    expect(screen.queryByText("Nothing here to read")).toBeNull();
    expect(screen.queryByText("Select a message to read it")).toBeNull();
  });

  it("says nothing unread matches a search that finds only read mail while unread mail alone is shown", async () => {
    await inTheInbox();
    fireEvent.click(await theControl("Show only unread messages"));
    fireEvent.change(screen.getByRole("searchbox", { name: "Search mail" }), {
      target: { value: "quarter" },
    });

    expect(await screen.findByText("Nothing unread matches that")).toBeTruthy();
    expect(screen.queryByText("Nothing here matches that")).toBeNull();
    expect(
      screen.getByText("Message text is searched only in mail held on this device"),
    ).toBeTruthy();
    // Nor does the pane beside it claim anything of mail the search may have hidden, or ask for a
    // choice there is nothing to make.
    expect(screen.queryByText("Nothing here to read")).toBeNull();
    expect(screen.queryByText("Nothing unread here")).toBeNull();
    expect(screen.queryByText("Select a message to read it")).toBeNull();

    fireEvent.click(await theControl("Show all messages"));
    expect(await screen.findByText("Nothing here matches that")).toBeTruthy();
    expect(screen.queryByText("Nothing unread matches that")).toBeNull();
  });
});

describe("App, a mail link the system hands over", () => {
  const LINK: MailLinkDto = {
    to: ["kappa@example.net"],
    cc: ["sigma@example.org"],
    bcc: [],
    subject: "About Tuesday",
    body: "Shall we?",
  };
  const field = (label: RegExp) =>
    screen.getByLabelText(label) as HTMLInputElement | HTMLTextAreaElement;
  /** What the core calls when the system hands a link over, once the window listens. */
  let handedOver: (() => void) | null = null;

  beforeEach(() => {
    handedOver = null;
    linkHandedOver.mockImplementation(async (handler) => {
      handedOver = handler;
      return () => {
        handedOver = null;
      };
    });
  });

  it("opens a new message with what the link asks for", async () => {
    overview.mockResolvedValue(ONE_ACCOUNT);
    takingTheLink.mockResolvedValueOnce(LINK);
    renderApp();

    await waitFor(() => expect(field(/^To$/).value).toBe("kappa@example.net"));
    expect(field(/^Copy to$/).value).toBe("sigma@example.org");
    expect(field(/^Subject$/).value).toBe("About Tuesday");
    expect(field(/^Message$/).value).toContain("Shall we?");
  });

  it("leaves the link with the core while nobody has connected a mailbox", async () => {
    // There is nothing to write it from: the onboarding and the first mailbox come first, and the
    // link is opened once there is one.
    tree.mockResolvedValue(sidebar([]));
    takingTheLink.mockResolvedValue(LINK);
    renderApp();

    expect(await screen.findByText(/connect your first mailbox/i)).toBeTruthy();
    await act(async () => {});
    expect(takingTheLink).not.toHaveBeenCalled();
    expect(linkHandedOver).not.toHaveBeenCalled();
  });

  it("leaves the link with the core while the window is greeting somebody", async () => {
    overview.mockResolvedValue(ONE_ACCOUNT);
    const stored = await preferences();
    preferences.mockResolvedValue({ ...stored, welcomed: false });
    takingTheLink.mockResolvedValue(LINK);
    renderApp();

    expect(
      await screen.findByRole("dialog", { name: "Welcome to Lyonoyl\u00a0Mail" }),
    ).toBeTruthy();
    await act(async () => {});
    expect(takingTheLink).not.toHaveBeenCalled();
  });

  it("asks about what is being written before a link opens another message, as an answer does", async () => {
    overview.mockResolvedValue(ONE_ACCOUNT);
    renderApp();
    await waitFor(() => expect(handedOver).not.toBeNull());
    fireEvent.click(await screen.findByRole("button", { name: /^compose$/i }));
    await waitFor(() => expect(field(/^Message$/).disabled).toBe(false));
    fireEvent.change(field(/^Subject$/), {
      target: { value: "half a thought" },
    });

    takingTheLink.mockResolvedValueOnce(LINK);
    await act(async () => handedOver?.());

    expect(
      await screen.findByRole("alertdialog", { name: "Save this as a draft?" }),
    ).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Save as draft" }));

    await waitFor(() => expect(field(/^To$/).value).toBe("kappa@example.net"));
    expect(keeping).toHaveBeenCalled();
    expect(field(/^Subject$/).value).toBe("About Tuesday");
  });
});

describe("App, the offer to open email links here", () => {
  const OFFER = "Make Lyonoyl Mail your default email app?";

  beforeEach(() => {
    overview.mockResolvedValue(ONE_ACCOUNT);
    offeringLinks.mockResolvedValue(true);
  });

  it("waits while an update shows in its place, and stands there once the update is put away", async () => {
    updates.mockResolvedValue({
      version: "1.1.0",
      bytes: 42_000_000,
      notes: { en: "what changed" },
    });
    renderApp();
    await screen.findByText(/A newer version of Lyonoyl Mail is out/);
    await act(async () => {});
    expect(screen.queryByText(OFFER)).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Hide this" }));

    expect(await screen.findByText(OFFER)).toBeTruthy();
  });

  it("waits while the settings are in front, whose top offers the same", async () => {
    renderApp();
    expect(await screen.findByText(OFFER)).toBeTruthy();

    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    await screen.findByRole("heading", { name: "Settings" });

    expect(screen.queryByText(OFFER)).toBeNull();
  });
});
