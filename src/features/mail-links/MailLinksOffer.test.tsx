import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { createTranslator, describeError, I18nProvider } from "@/shared/i18n";
import type { CommandError } from "@/shared/ipc/generated/CommandError";
import type { MailLinksShownDto } from "@/shared/ipc/generated/MailLinksShownDto";
import type { MailLinksTakenDto } from "@/shared/ipc/generated/MailLinksTakenDto";
import type { PreferencesDto } from "@/shared/ipc/generated/PreferencesDto";
import { MailLinksOffer } from "./MailLinksOffer";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return {
    ...actual,
    mailLinksOffered: vi.fn(),
    mailLinksShown: vi.fn(),
    takeMailLinks: vi.fn(),
    setAskedAboutMailLinks: vi.fn(),
  };
});

const client = await import("@/shared/ipc/client");
const offering = vi.mocked(client.mailLinksOffered);
const reading = vi.mocked(client.mailLinksShown);
const taking = vi.mocked(client.takeMailLinks);
const declining = vi.mocked(client.setAskedAboutMailLinks);

/** The product's name is kept on one line, by a space that does not break. */
const OFFER = "Make Lyonoyl\u00a0Mail your default email app?";
const ON_WINDOWS =
  "To finish, choose Lyonoyl\u00a0Mail for email in Windows Settings";
const NOT_TAKEN = "Lyonoyl\u00a0Mail did not become your default email app";

const ELSEWHERE: MailLinksShownDto = {
  openedBy: { kind: "elsewhere", name: "Kappa Mail", icon: null },
  canTake: true,
};
const HERE: MailLinksShownDto = { openedBy: { kind: "here" }, canTake: true };

/** The window coming forward, as it does when the system's own page or question closes. */
function comeForward() {
  act(() => {
    window.dispatchEvent(new Event("focus"));
  });
}

/** The button of the strip that says this. */
const pressable = (name: string) =>
  screen.getByRole("button", { name }) as HTMLButtonElement;

function show(
  props: { folded?: boolean; waiting?: boolean; onUnfold?: () => void } = {},
) {
  return render(
    <I18nProvider initial="en">
      <MailLinksOffer {...props} />
    </I18nProvider>,
  );
}

/** A promise the test settles by hand, for an answer still on its way. */
function later<T>() {
  let settle: (value: T) => void = () => {};
  const promise = new Promise<T>((resolve) => {
    settle = resolve;
  });
  return { promise, settle };
}

beforeEach(() => {
  offering.mockReset();
  offering.mockResolvedValue(true);
  reading.mockReset();
  reading.mockResolvedValue(ELSEWHERE);
  taking.mockReset();
  taking.mockResolvedValue("done");
  declining.mockReset();
  declining.mockResolvedValue({} as PreferencesDto);
});

afterEach(cleanup);

describe("the offer to open email links here", () => {
  it("offers once it is due, with a way to take email links and a way to turn it down", async () => {
    show();

    const strip = await screen.findByRole("status");
    expect(strip.textContent).toContain(OFFER);
    expect(
      [...strip.querySelectorAll("button")].map((one) => one.textContent),
    ).toEqual(["Make default", "No thanks"]);
  });

  it("draws nothing when it is not due", async () => {
    offering.mockResolvedValue(false);
    show();

    await waitFor(() => expect(offering).toHaveBeenCalledTimes(1));
    await act(async () => {});
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("draws nothing when the core cannot work it out", async () => {
    offering.mockRejectedValue({ code: "internal", message: "", path: null });
    show();

    await waitFor(() => expect(offering).toHaveBeenCalledTimes(1));
    await act(async () => {});
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("asks for email links when the person says so, and goes once the system hands them here", async () => {
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Make default" }));

    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    expect(taking).toHaveBeenCalledTimes(1);
    expect(declining).not.toHaveBeenCalled();
  });

  it("stays when the choice waits in the system's own page, and says where to make it", async () => {
    taking.mockResolvedValue("askedTheSystem");
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Make default" }));

    const strip = screen.getByRole("status");
    await waitFor(() => expect(strip.textContent).toContain(ON_WINDOWS));
    expect(strip.textContent).toContain(OFFER);
    expect(pressable("Make default").disabled).toBe(false);
    expect(pressable("No thanks").disabled).toBe(false);
  });

  it("goes once the links have come here, which it asks each time the window comes forward", async () => {
    taking.mockResolvedValue("askedTheSystem");
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Make default" }));
    await waitFor(() =>
      expect(screen.getByRole("status").textContent).toContain(ON_WINDOWS),
    );

    // Back from the system's page without choosing: it stays as it was.
    comeForward();
    await waitFor(() => expect(reading).toHaveBeenCalledTimes(1));
    await act(async () => {});
    expect(screen.getByRole("status").textContent).toContain(ON_WINDOWS);

    reading.mockResolvedValue(HERE);
    comeForward();

    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    expect(offering).toHaveBeenCalledTimes(1);
  });

  it("stays when the links did not come here, and says so", async () => {
    taking.mockResolvedValue("refused");
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Make default" }));

    await waitFor(() =>
      expect(screen.getByRole("status").textContent).toContain(NOT_TAKEN),
    );
    expect(screen.getByRole("status").textContent).not.toContain(ON_WINDOWS);
    expect(pressable("Make default").disabled).toBe(false);
  });

  it("says what went wrong when the answer could not be had, and stays", async () => {
    const failure: CommandError = {
      code: "storageUnavailable",
      message: "",
      path: null,
    };
    taking.mockRejectedValue(failure);
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Make default" }));

    expect((await screen.findByRole("alert")).textContent).toBe(
      describeError(failure, createTranslator("en")),
    );
    expect(screen.getByRole("status").textContent).toContain(OFFER);
  });

  it("asks afresh when pressed again, without what the last press said", async () => {
    taking.mockResolvedValue("refused");
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Make default" }));
    await waitFor(() =>
      expect(screen.getByRole("status").textContent).toContain(NOT_TAKEN),
    );

    const answer = later<MailLinksTakenDto>();
    taking.mockReturnValue(answer.promise);
    fireEvent.click(pressable("Make default"));

    expect(screen.getByRole("status").textContent).not.toContain(NOT_TAKEN);
    await act(async () => answer.settle("done"));
    expect(screen.queryByRole("status")).toBeNull();
    expect(taking).toHaveBeenCalledTimes(2);
  });

  it("is put away by \"No thanks\" after a press that left it up", async () => {
    taking.mockResolvedValue("refused");
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Make default" }));
    await waitFor(() =>
      expect(screen.getByRole("status").textContent).toContain(NOT_TAKEN),
    );

    fireEvent.click(pressable("No thanks"));

    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    expect(declining).toHaveBeenCalledWith(true);
  });

  it("goes for good when it is turned down", async () => {
    show();
    fireEvent.click(await screen.findByRole("button", { name: "No thanks" }));

    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    expect(declining).toHaveBeenCalledWith(true);
    expect(taking).not.toHaveBeenCalled();
  });

  it("goes even when its answer could not be written down", async () => {
    declining.mockRejectedValue({ code: "storageUnavailable", message: "", path: null });
    show();
    fireEvent.click(await screen.findByRole("button", { name: "No thanks" }));

    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
  });

  it("shuts both buttons while the answer is on its way, so a second press asks nothing more", async () => {
    const answer = later<MailLinksTakenDto>();
    taking.mockReturnValue(answer.promise);
    show();
    const take = await screen.findByRole("button", { name: "Make default" });

    fireEvent.click(take);
    fireEvent.click(take);
    fireEvent.click(pressable("No thanks"));

    expect((take as HTMLButtonElement).disabled).toBe(true);
    expect(pressable("No thanks").disabled).toBe(true);
    expect(taking).toHaveBeenCalledTimes(1);
    expect(declining).not.toHaveBeenCalled();

    await act(async () => answer.settle("done"));
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("is asked again when the window comes forward", async () => {
    offering.mockResolvedValue(false);
    show();
    await waitFor(() => expect(offering).toHaveBeenCalledTimes(1));

    offering.mockResolvedValue(true);
    act(() => {
      window.dispatchEvent(new Event("focus"));
    });

    expect(await screen.findByRole("status")).toBeTruthy();
  });

  it("does not come back under the person who just answered it", async () => {
    // The window comes forward again as the system's own question closes, before the core has
    // written the answer down: asked then, the core would still say the offer is due.
    const answer = later<MailLinksTakenDto>();
    taking.mockReturnValue(answer.promise);
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Make default" }));

    comeForward();
    await waitFor(() => expect(reading).toHaveBeenCalledTimes(1));
    await act(async () => answer.settle("done"));
    comeForward();
    await act(async () => {});

    expect(offering).toHaveBeenCalledTimes(1);
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("does not come back after it waited, once a press has answered it", async () => {
    taking.mockResolvedValue("askedTheSystem");
    const { rerender } = show();
    fireEvent.click(await screen.findByRole("button", { name: "Make default" }));
    await waitFor(() =>
      expect(screen.getByRole("status").textContent).toContain(ON_WINDOWS),
    );
    const again = (waiting: boolean) =>
      rerender(
        <I18nProvider initial="en">
          <MailLinksOffer waiting={waiting} />
        </I18nProvider>,
      );

    again(true);
    again(false);
    await act(async () => {});

    expect(screen.queryByRole("status")).toBeNull();
    expect(offering).toHaveBeenCalledTimes(1);
  });

  it("waits while something holds its place, and asks again once nothing does", async () => {
    const { rerender } = show({ waiting: true });
    await act(async () => {});
    expect(offering).not.toHaveBeenCalled();
    expect(screen.queryByRole("status")).toBeNull();

    rerender(
      <I18nProvider initial="en">
        <MailLinksOffer waiting={false} />
      </I18nProvider>,
    );

    expect(await screen.findByRole("status")).toBeTruthy();
    expect(offering).toHaveBeenCalledTimes(1);
  });

  it("does not show again what was due before it waited, until the core says it still is", async () => {
    // Answered in the settings while it waited, it would otherwise flash back for as long as the
    // core takes to say it is not due any more.
    const { rerender } = show();
    await screen.findByRole("status");
    const again = (waiting: boolean) =>
      rerender(
        <I18nProvider initial="en">
          <MailLinksOffer waiting={waiting} />
        </I18nProvider>,
      );

    again(true);
    const asked = later<boolean>();
    offering.mockReturnValue(asked.promise);
    again(false);

    expect(screen.queryByRole("status")).toBeNull();
    await act(async () => asked.settle(false));
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("is a mark in the folded sidebar, whose hint asks the same and whose press opens the sidebar", async () => {
    const onUnfold = vi.fn();
    show({ folded: true, onUnfold });

    fireEvent.click(await screen.findByRole("button", { name: OFFER }));

    expect(onUnfold).toHaveBeenCalledTimes(1);
    expect(taking).not.toHaveBeenCalled();
    expect(declining).not.toHaveBeenCalled();
  });
});
