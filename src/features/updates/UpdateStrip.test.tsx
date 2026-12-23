import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { I18nProvider } from "@/shared/i18n";
import type { OfferedDto } from "@/shared/ipc/generated/OfferedDto";
import { handToTheStrip, useStripOffer } from "./stripOffer";
import { UpdateCheck } from "./UpdateCheck";
import { UpdateStrip } from "./UpdateStrip";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return {
    ...actual,
    lookForAnUpdate: vi.fn(),
    installTheUpdate: vi.fn(),
    onUpdateComing: vi.fn(),
    onUpdatePutting: vi.fn(),
    restartIntoTheNewVersion: vi.fn(),
    tellOfAnUpdate: vi.fn(),
    onInstallFromANotice: vi.fn(),
  };
});

const {
  lookForAnUpdate,
  installTheUpdate,
  onUpdateComing,
  onUpdatePutting,
  restartIntoTheNewVersion,
  tellOfAnUpdate,
  onInstallFromANotice,
} = await import("@/shared/ipc/client");
const looking = vi.mocked(lookForAnUpdate);
const installing = vi.mocked(installTheUpdate);
const coming = vi.mocked(onUpdateComing);
const putting = vi.mocked(onUpdatePutting);
const restarting = vi.mocked(restartIntoTheNewVersion);
const telling = vi.mocked(tellOfAnUpdate);
const noticing = vi.mocked(onInstallFromANotice);

const OFFERED: OfferedDto = {
  version: "1.1.0",
  bytes: 42_000_000,
  notes: { en: "what changed" },
};

/** The handler the component gave the download event, so a test can feed it. */
let tellItHowFar:
  ((how: { soFar: number; whole: number | null }) => void) | null;
let tellItPutting: (() => void) | null;
/** The handler the component gave Install pressed on a notice, so a test can press it. */
let pressOnTheNotice: (() => void) | null;

function show(className?: string) {
  render(
    <I18nProvider initial="en">
      <UpdateStrip className={className} />
    </I18nProvider>,
  );
}

describe("the update strip", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    tellItHowFar = null;
    tellItPutting = null;
    pressOnTheNotice = null;

    looking.mockResolvedValue(null);
    installing.mockResolvedValue("swapped");
    coming.mockImplementation((handle) => {
      tellItHowFar = handle;
      return Promise.resolve(() => {});
    });
    restarting.mockResolvedValue(undefined);
    putting.mockImplementation((handle) => {
      tellItPutting = handle;
      return Promise.resolve(() => {});
    });
    telling.mockResolvedValue(undefined);
    noticing.mockImplementation((handle) => {
      pressOnTheNotice = handle;
      return Promise.resolve(() => {});
    });
  });

  // Put back whatever the test took, and after a failure too: a test that dies holding the clock
  // leaves every test after it waiting on one that does not move.
  afterEach(() => {
    vi.useRealTimers();
  });

  it("tells the foot whether it is showing, for what waits for its place", async () => {
    looking.mockResolvedValue(OFFERED);
    const onShowing = vi.fn();
    render(
      <I18nProvider initial="en">
        <UpdateStrip onShowing={onShowing} />
      </I18nProvider>,
    );

    await waitFor(() => expect(onShowing).toHaveBeenLastCalledWith(true));
    expect(onShowing).toHaveBeenNthCalledWith(1, false);

    fireEvent.click(screen.getByRole("button", { name: "Hide this" }));
    await waitFor(() => expect(onShowing).toHaveBeenLastCalledWith(false));
  });

  it("asks nothing about looking for updates, which the onboarding and the settings ask", async () => {
    // A third place asking the same question would ask it of somebody who already answered it, or
    // who will be asked again by the onboarding at the next start.
    looking.mockResolvedValue(OFFERED);
    show();

    const said = await screen.findByRole("status");
    expect(screen.queryByRole("group")).toBeNull();
    expect(within(said).getAllByRole("button").map((one) => one.textContent)).toEqual([
      "Install",
      "Hide this",
    ]);
  });

  /// A corner that says "you are up to date" all day is a corner people stop reading.
  it("draws nothing at all when there is nothing to say", async () => {
    show();

    await waitFor(() => expect(looking).toHaveBeenCalled());
    expect(screen.queryByRole("status")).toBeNull();
  });

  /// And nothing when the check itself failed, because nobody asked for it.
  it("says nothing when the check could not be made", async () => {
    looking.mockRejectedValue({ code: "offline", message: "", path: null });
    show();

    await waitFor(() => expect(looking).toHaveBeenCalled());
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("stands where the foot puts it", async () => {
    // The foot gives it a line of its own above the activity line and the gear. Dropped on the
    // way, the strip would squeeze in beside them.
    looking.mockResolvedValue(OFFERED);
    show("basis-full");

    const said = await screen.findByRole("status");
    expect(said.className.split(/\s+/)).toContain("basis-full");
  });

  it("stands for an offer in the folded sidebar with a mark whose press opens it", async () => {
    // Hidden there instead, an offer would wait unseen for as long as somebody keeps it folded.
    looking.mockResolvedValue(OFFERED);
    const onUnfold = vi.fn();
    render(
      <I18nProvider initial="en">
        <UpdateStrip folded onUnfold={onUnfold} />
      </I18nProvider>,
    );

    const said = await screen.findByRole("status");
    const mark = within(said).getByRole("button");
    expect(mark.textContent).toContain("1.1.0");
    expect(mark.querySelector("svg.lucide-circle-arrow-up")).toBeTruthy();
    // Its buttons are the open sidebar's.
    expect(screen.queryByRole("button", { name: "Install" })).toBeNull();

    fireEvent.click(mark);
    expect(onUnfold).toHaveBeenCalledTimes(1);
  });

  it("says what is out, how large it is, and offers to install it", async () => {
    looking.mockResolvedValue(OFFERED);
    show();

    const said = await screen.findByRole("status");
    expect(said.textContent).toContain("1.1.0");
    // The size goes through the formatter every other screen uses rather than being spelled here.
    expect(said.textContent).toContain("42");
    expect(screen.getByRole("button", { name: "Install" })).toBeTruthy();
  });

  /// The whole reason the progress exists: a long wait with nothing moving reads as a dead control.
  it("shows how much has arrived while it comes down", async () => {
    looking.mockResolvedValue(OFFERED);
    // Never settles, so the strip stays in the state a person would be watching.
    installing.mockImplementation(() => new Promise(() => {}));
    show();

    fireEvent.click(await screen.findByRole("button", { name: "Install" }));

    await waitFor(() => expect(tellItHowFar).not.toBeNull());
    act(() => tellItHowFar?.({ soFar: 21_000_000, whole: 42_000_000 }));

    const bar = await screen.findByRole("progressbar");
    expect(bar.getAttribute("value")).toBe("21000000");
    expect(bar.getAttribute("max")).toBe("42000000");
  });

  /// A host that never said how large it is cannot have a bar drawn against nothing.
  it("counts what has arrived when nobody said how much is coming", async () => {
    looking.mockResolvedValue(OFFERED);
    installing.mockImplementation(() => new Promise(() => {}));
    show();

    fireEvent.click(await screen.findByRole("button", { name: "Install" }));

    await waitFor(() => expect(tellItHowFar).not.toBeNull());
    act(() => tellItHowFar?.({ soFar: 7_000_000, whole: null }));

    await waitFor(() => expect(screen.queryByRole("progressbar")).toBeNull());
    expect((await screen.findByRole("status")).textContent).toContain("7");
  });

  /// The gap between the last byte and the restart is its own wait and gets its own word.
  it("says it is putting it in place once the download is over", async () => {
    looking.mockResolvedValue(OFFERED);
    installing.mockImplementation(() => new Promise(() => {}));
    show();

    fireEvent.click(await screen.findByRole("button", { name: "Install" }));
    await waitFor(() => expect(tellItPutting).not.toBeNull());
    act(() => tellItHowFar?.({ soFar: 42_000_000, whole: 42_000_000 }));
    act(() => tellItPutting?.());

    const said = await screen.findByRole("status");
    expect(said.textContent).toContain("Putting it in place");
  });

  it("asks for a restart once it is installed", async () => {
    looking.mockResolvedValue(OFFERED);
    show();

    fireEvent.click(await screen.findByRole("button", { name: "Install" }));

    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Restart now" })).toBeTruthy(),
    );
  });

  /// The button starts the application again rather than reloading what it draws.
  ///
  /// The swap replaced the bundle on disk and threw the old one away; the process asking is still
  /// the old binary, so a reload would leave somebody running the version they were just told they
  /// had left — and the screen saying what changed, which compares the note against the version
  /// running, could never appear.
  it("restarts the application rather than the window", async () => {
    looking.mockResolvedValue(OFFERED);
    show();

    fireEvent.click(await screen.findByRole("button", { name: "Install" }));
    fireEvent.click(await screen.findByRole("button", { name: "Restart now" }));

    await waitFor(() => expect(restarting).toHaveBeenCalled());
  });

  /// Pressing Install when the project no longer offers anything is not an install.
  ///
  /// The command asks again rather than trusting what this window was shown minutes ago, so this is
  /// an ordinary answer. Saying "installed" over it told somebody their application had been
  /// replaced when nothing had been fetched at all.
  it("does not claim an install when there was nothing newer after all", async () => {
    looking.mockResolvedValue(OFFERED);
    installing.mockResolvedValue("nothingNewer");
    show();

    fireEvent.click(await screen.findByRole("button", { name: "Install" }));

    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    expect(screen.queryByRole("button", { name: "Restart now" })).toBeNull();
  });

  /// A download carrying somebody else's signature is not a bad afternoon, and is not described as
  /// one.
  it("tells a wrong signature apart from a download that did not arrive", async () => {
    looking.mockResolvedValue(OFFERED);
    installing.mockRejectedValue({
      code: "providerProtocol",
      message: "",
      path: null,
    });
    show();

    fireEvent.click(await screen.findByRole("button", { name: "Install" }));

    await waitFor(() =>
      expect((screen.getByRole("status") as HTMLElement).textContent).toContain(
        "different signature",
      ),
    );
  });

  it("says plainly when the download did not arrive, and offers to try again", async () => {
    looking.mockResolvedValue(OFFERED);
    installing.mockRejectedValue({ code: "offline", message: "", path: null });
    show();

    fireEvent.click(await screen.findByRole("button", { name: "Install" }));

    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Try again" })).toBeTruthy(),
    );
    expect(screen.getByRole("status").textContent).toContain(
      "could not be downloaded",
    );
  });

  /// Dismissing the system's question for a password is somebody stopping the install themselves,
  /// not a failure: nothing was replaced, and the version is offered again.
  it("offers the version again when somebody dismissed the question for their password", async () => {
    looking.mockResolvedValue(OFFERED);
    installing.mockRejectedValue({ code: "cancelled", message: "", path: null });
    show();

    fireEvent.click(await screen.findByRole("button", { name: "Install" }));

    expect(await screen.findByRole("button", { name: "Install" })).toBeTruthy();
    expect(installing).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("status").textContent).toContain("1.1.0");
    expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
  });

  /// An offer arriving mid-download does not replace what somebody is watching.
  ///
  /// The strip asks again while the window stays open, and a window left up for a fortnight is
  /// exactly where a second answer lands on top of a first — with a person watching a bar that
  /// turns back into the button they already pressed.
  it("does not put an offer over a download in progress", async () => {
    // `shouldAdvanceTime` because the waiting below is real: without it every `waitFor` in this
    // test sits on a clock that never moves and the test dies of its own timeout.
    vi.useFakeTimers({ shouldAdvanceTime: true });
    looking.mockResolvedValue(OFFERED);
    installing.mockImplementation(() => new Promise(() => {}));
    show();

    fireEvent.click(await screen.findByRole("button", { name: "Install" }));
    await waitFor(() => expect(tellItHowFar).not.toBeNull());
    act(() => tellItHowFar?.({ soFar: 21_000_000, whole: 42_000_000 }));

    // The hour really passes, so the interval really fires and really asks again.
    const askedBefore = looking.mock.calls.length;
    await act(async () => {
      await vi.advanceTimersByTimeAsync(60 * 60 * 1000);
    });

    expect(looking.mock.calls.length).toBeGreaterThan(askedBefore);
    expect(screen.queryByRole("progressbar")).not.toBeNull();
    expect(screen.queryByRole("button", { name: "Install" })).toBeNull();
  });

  /// Somebody who is not going to update now can put it away, and it does not come back at them.
  it("can be put away", async () => {
    looking.mockResolvedValue(OFFERED);
    show();

    fireEvent.click(await screen.findByRole("button", { name: "Hide this" }));

    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
  });

  /// What it finds on its own, it has the core tell of to somebody looking at something else, in the
  /// notice's words in the language the window shows.
  it("has the core tell of a version it found on its own, in the notice's words", async () => {
    looking.mockResolvedValue(OFFERED);
    show();

    await waitFor(() =>
      expect(telling).toHaveBeenCalledWith(
        "1.1.0",
        "Version 1.1.0 is out",
        "Install",
      ),
    );
    expect(telling).toHaveBeenCalledTimes(1);
  });

  it("has nobody told of a version somebody found by asking", async () => {
    show();
    await waitFor(() => expect(looking).toHaveBeenCalled());

    act(() => handToTheStrip(OFFERED));
    expect(await screen.findByRole("button", { name: "Install" })).toBeTruthy();

    expect(telling).not.toHaveBeenCalled();
  });

  it("has nobody told again of a version it offers already, or of one somebody hid", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    looking.mockResolvedValue(OFFERED);
    show();
    await waitFor(() => expect(telling).toHaveBeenCalledTimes(1));

    // The hour passes with the version on offer, and it is found again.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(60 * 60 * 1000);
    });
    // Hidden, and found again an hour later.
    fireEvent.click(screen.getByRole("button", { name: "Hide this" }));
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    await act(async () => {
      await vi.advanceTimersByTimeAsync(60 * 60 * 1000);
    });

    expect(looking.mock.calls.length).toBeGreaterThanOrEqual(3);
    expect(telling).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("goes on offering the version when the notice could not be decided on", async () => {
    looking.mockResolvedValue(OFFERED);
    telling.mockRejectedValue({ code: "internal", message: "", path: null });
    show();

    expect(await screen.findByRole("button", { name: "Install" })).toBeTruthy();
    await waitFor(() => expect(telling).toHaveBeenCalled());
    expect(screen.getAllByRole("status")).toHaveLength(1);
    expect(screen.getByRole("status").textContent).toContain("1.1.0");
  });

  /// Install on the notice is the strip's own: the same download, the same bar, the same restart.
  it("installs what it offers when Install is pressed on the notice", async () => {
    looking.mockResolvedValue(OFFERED);
    installing.mockImplementation(() => new Promise(() => {}));
    show();
    expect(await screen.findByRole("button", { name: "Install" })).toBeTruthy();

    act(() => pressOnTheNotice?.());

    await waitFor(() => expect(installing).toHaveBeenCalledTimes(1));
    expect(screen.getByRole("progressbar")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Install" })).toBeNull();
  });

  it("installs a version somebody hid when Install is pressed on the notice after all", async () => {
    looking.mockResolvedValue(OFFERED);
    installing.mockImplementation(() => new Promise(() => {}));
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Hide this" }));
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());

    act(() => pressOnTheNotice?.());

    await waitFor(() => expect(installing).toHaveBeenCalledTimes(1));
    expect(screen.getByRole("status").textContent).toContain("of");
  });

  it("tries again when Install is pressed on the notice after an install failed", async () => {
    looking.mockResolvedValue(OFFERED);
    installing.mockRejectedValueOnce({
      code: "offline",
      message: "",
      path: null,
    });
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Install" }));
    expect(
      await screen.findByRole("button", { name: "Try again" }),
    ).toBeTruthy();
    installing.mockImplementation(() => new Promise(() => {}));

    act(() => pressOnTheNotice?.());

    await waitFor(() => expect(installing).toHaveBeenCalledTimes(2));
    expect(screen.queryByRole("button", { name: "Try again" })).toBeNull();
  });

  it("starts one download however often Install is pressed on the notice", async () => {
    looking.mockResolvedValue(OFFERED);
    installing.mockImplementation(() => new Promise(() => {}));
    show();
    expect(await screen.findByRole("button", { name: "Install" })).toBeTruthy();

    // Twice before the strip has drawn the first: what it is doing has not caught up yet.
    act(() => {
      pressOnTheNotice?.();
      pressOnTheNotice?.();
    });
    fireEvent.click(
      screen.queryByRole("button", { name: "Install" }) ?? document.body,
    );
    act(() => pressOnTheNotice?.());

    await waitFor(() => expect(tellItHowFar).not.toBeNull());
    expect(installing).toHaveBeenCalledTimes(1);
  });

  it("installs nothing when Install is pressed on the notice with nothing on offer", async () => {
    show();
    await waitFor(() => expect(pressOnTheNotice).not.toBeNull());
    await waitFor(() => expect(looking).toHaveBeenCalled());

    act(() => pressOnTheNotice?.());

    expect(installing).not.toHaveBeenCalled();
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("installs nothing again when Install is pressed on the notice once it is installed", async () => {
    looking.mockResolvedValue(OFFERED);
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Install" }));
    expect(
      await screen.findByRole("button", { name: "Restart now" }),
    ).toBeTruthy();

    act(() => pressOnTheNotice?.());

    expect(installing).toHaveBeenCalledTimes(1);
    expect(screen.getByRole("button", { name: "Restart now" })).toBeTruthy();
  });

  /// A person who asked in the About panel asked this time: what it found is offered here, where
  /// an update is installed, even for a version they hid before.
  it("offers a version the About panel found, over one somebody hid", async () => {
    looking.mockResolvedValue(OFFERED);
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Hide this" }));
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());

    act(() => handToTheStrip(OFFERED));

    expect(await screen.findByRole("button", { name: "Install" })).toBeTruthy();
  });

  it("takes a version the About panel found before the strip was drawn", async () => {
    act(() => handToTheStrip({ ...OFFERED, version: "1.2.0" }));
    show();

    expect(
      await screen.findByText(/A newer version of Lyonoyl.Mail is out — 1\.2\.0/),
    ).toBeTruthy();
  });

  it("does not put a version the About panel found over a download in progress", async () => {
    looking.mockResolvedValue(OFFERED);
    installing.mockImplementation(() => new Promise(() => {}));
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Install" }));
    await waitFor(() => expect(tellItHowFar).not.toBeNull());
    act(() => tellItHowFar?.({ soFar: 21_000_000, whole: 42_000_000 }));

    act(() => handToTheStrip({ ...OFFERED, version: "1.2.0" }));

    expect(screen.queryByRole("progressbar")).not.toBeNull();
    expect(screen.queryByRole("button", { name: "Install" })).toBeNull();
  });

  it("tells the About panel what it is doing, and nothing once it is gone", async () => {
    looking.mockResolvedValue(OFFERED);
    installing.mockImplementation(() => new Promise(() => {}));
    const told: unknown[] = [];
    function Panel() {
      told.push(useStripOffer());
      return null;
    }
    const { unmount } = render(
      <I18nProvider initial="en">
        <UpdateStrip />
        <Panel />
      </I18nProvider>,
    );
    expect(told[told.length - 1]).toBeNull();

    fireEvent.click(await screen.findByRole("button", { name: "Install" }));
    await waitFor(() =>
      expect(told).toContainEqual({ at: "offering", version: "1.1.0" }),
    );
    await waitFor(() =>
      expect(told[told.length - 1]).toEqual({ at: "installing", version: "1.1.0" }),
    );

    unmount();
    function After() {
      told.push(useStripOffer());
      return null;
    }
    render(<After />);
    expect(told[told.length - 1]).toBeNull();
  });

  // A failed install is the strip's to explain, so a panel opened beside one offers nothing: neither
  // the version the strip could not install nor a look for another.
  it("leaves the About panel nothing to offer beside an install that failed", async () => {
    looking.mockResolvedValue(OFFERED);
    installing.mockRejectedValue({ code: "notOursToReplace", message: "", path: null });
    const { rerender } = render(
      <I18nProvider initial="en">
        <UpdateStrip />
      </I18nProvider>,
    );
    fireEvent.click(await screen.findByRole("button", { name: "Install" }));
    await screen.findByText("Lyonoyl Mail cannot replace this copy of itself");

    // The panel is opened now. Drawing it is a render, and React finishes what the strip's last one
    // left to do before it starts one, so the panel reads what the strip says about the failure.
    rerender(
      <I18nProvider initial="en">
        <UpdateStrip />
        <UpdateCheck />
      </I18nProvider>,
    );

    expect(screen.getByText("Lyonoyl Mail cannot replace this copy of itself")).toBeTruthy();
    expect(screen.queryByText(/install it from the sidebar/)).toBeNull();
    expect(screen.queryByRole("button", { name: "Check for updates" })).toBeNull();
  });

  it("names the reason an install did not happen, and names each one only once", async () => {
    // Each reason has a sentence of its own, and a crossed wire is invisible otherwise: a copy that
    // cannot be replaced, told "that download carries a different signature", hears an accusation
    // against whoever served the file.
    const said = async (code: string) => {
      looking.mockResolvedValue(OFFERED);
      installing.mockRejectedValue({ code, message: "", path: null });
      show();
      fireEvent.click(await screen.findByRole("button", { name: "Install" }));
      // Waited until the strip has stopped showing the download rather than until it says the
      // expected words: waiting for the answer would turn a wrong sentence into a timeout, and a
      // timeout does not say what was shown instead.
      const line = await waitFor(() => {
        const found = screen.getByRole("status").textContent ?? "";
        expect(found).not.toMatch(/of \d+ MB/);
        expect(found).not.toContain("Install");
        return found;
      });
      // Each reason gets its own strip: `show` renders and this file's `afterEach` clears up, so
      // three renders inside one test would leave three strips for the query to choose from.
      cleanup();
      return line;
    };

    expect(await said("notOursToReplace")).toContain(
      "cannot replace this copy",
    );
    expect(await said("providerProtocol")).toContain("different signature");
    expect(await said("storageUnavailable")).toContain("nowhere to put");
  });
});
