import { act, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { I18nProvider } from "@/shared/i18n";
import type { LinkAsked } from "@/shared/ipc/generated/LinkAsked";
import type { MessageBodyDto } from "@/shared/ipc/generated/MessageBodyDto";
import { ForwardedOriginal } from "./ForwardedOriginal";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return {
    ...actual,
    openOriginalBody: vi.fn(),
    closeMessageBody: vi.fn(),
    onMessageLink: vi.fn(),
    openLink: vi.fn(),
    writeFromLink: vi.fn(),
  };
});

const {
  openOriginalBody,
  closeMessageBody,
  onMessageLink,
  openLink,
  writeFromLink,
} = await import("@/shared/ipc/client");
const writingFrom = vi.mocked(writeFromLink);
const drawing = vi.mocked(openOriginalBody);
const closing = vi.mocked(closeMessageBody);
const listening = vi.mocked(onMessageLink);
const opening = vi.mocked(openLink);

/** The handler the frame registered, so a test can play a link being followed. */
let followed: ((link: LinkAsked) => void) | null = null;

function body(over: Partial<MessageBodyDto> = {}): MessageBodyDto {
  return {
    name: "b-1",
    url: "lyomsg://localhost/b-1",
    kind: "html",
    remoteBlocked: 0,
    remoteInvisible: 0,
    remoteNotShown: 0,
    remoteNotHad: 0,
    truncated: false,
    attachments: [],
    ...over,
  };
}

function aLink(over: Partial<LinkAsked> = {}): LinkAsked {
  return {
    name: "l-1",
    host: "example.com",
    hostAsWritten: null,
    url: "https://example.com/a",
    tagsRemoved: 0,
    says: null,
    alwaysAsked: false,
    mailto: false,
    ...over,
  };
}

function show(token = "t-original") {
  return render(
    <I18nProvider initial="en">
      <ForwardedOriginal token={token} fromAccount={null} />
    </I18nProvider>,
  );
}

beforeEach(() => {
  writingFrom.mockReset();
  drawing.mockReset();
  drawing.mockResolvedValue(body());
  closing.mockReset();
  closing.mockResolvedValue(undefined);
  listening.mockReset();
  opening.mockReset();
  opening.mockResolvedValue(undefined);
  followed = null;
  listening.mockImplementation(async (handler) => {
    followed = handler;
    return () => {
      followed = null;
    };
  });
});

describe("the message passed on in its own form", () => {
  it("is drawn from the token it is held under, in a frame that runs nothing and sends no referrer", async () => {
    show();

    const frame = (await screen.findByTitle(
      "Forwarded message",
    )) as HTMLIFrameElement;
    await waitFor(() =>
      expect(frame.getAttribute("src")).toBe("lyomsg://localhost/b-1"),
    );
    expect(drawing.mock.lastCall?.[0]).toBe("t-original");
    expect(frame.getAttribute("sandbox")).toBe("");
    expect(frame.getAttribute("referrerpolicy")).toBe("no-referrer");
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("draws nothing when it cannot be drawn", async () => {
    // Refused, or drawn as nothing: the message still goes whole beneath what is written, and a
    // frame showing nothing would only say something is wrong with it.
    for (const answer of [
      () =>
        drawing.mockRejectedValue({
          code: "invalidRequest",
          message: "",
          path: null,
        }),
      () => drawing.mockResolvedValue(body({ kind: "nothing" })),
    ]) {
      drawing.mockReset();
      answer();
      const { unmount } = show();
      await waitFor(() => expect(drawing).toHaveBeenCalled());
      await act(async () => {});

      expect(screen.queryByTitle("Forwarded message")).toBeNull();
      expect(screen.queryByRole("alert")).toBeNull();
      unmount();
    }
  });

  it("asks about a link followed in it", async () => {
    show();
    await waitFor(() =>
      expect(screen.getByTitle("Forwarded message").getAttribute("src")).toBe(
        "lyomsg://localhost/b-1",
      ),
    );
    await waitFor(() => expect(followed).not.toBeNull());

    await act(async () => followed?.(aLink()));
    expect((await screen.findByRole("dialog")).textContent).toMatch(
      /example\.com/,
    );
  });

  it("opens a link followed in it at once where the question is turned off", async () => {
    render(
      <I18nProvider initial="en">
        <ForwardedOriginal
          token="t-original"
          fromAccount={null}
          askBeforeLinks={false}
        />
      </I18nProvider>,
    );
    await waitFor(() => expect(followed).not.toBeNull());

    act(() => followed?.(aLink()));

    await waitFor(() => expect(opening).toHaveBeenCalledWith("l-1"));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("opens a new message for a mail link followed in it, from the account the message came to", async () => {
    writingFrom.mockResolvedValue({
      to: ["kappa@example.net"],
      cc: [],
      bcc: [],
      subject: "Tuesday",
      body: "",
    });
    const onWrite = vi.fn();
    render(
      <I18nProvider initial="en">
        <ForwardedOriginal token="t-original" fromAccount="acc-2" onWrite={onWrite} />
      </I18nProvider>,
    );
    await waitFor(() => expect(followed).not.toBeNull());

    await act(async () =>
      followed?.(aLink({ name: "m-1", url: "mailto:kappa@example.net", host: "", mailto: true })),
    );

    await waitFor(() =>
      expect(onWrite).toHaveBeenCalledWith({
        to: "kappa@example.net",
        cc: "",
        bcc: "",
        subject: "Tuesday",
        body: "",
        answering: null,
        chain: [],
        fromAccount: "acc-2",
      }),
    );
    expect(writingFrom).toHaveBeenCalledWith("m-1");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("writes from whatever the composer names now, not what it named first", async () => {
    writingFrom.mockResolvedValue({
      to: ["kappa@example.net"],
      cc: [],
      bcc: [],
      subject: "",
      body: "",
    });
    const first = vi.fn();
    const now = vi.fn();
    const { rerender } = render(
      <I18nProvider initial="en">
        <ForwardedOriginal token="t-original" fromAccount="acc-1" onWrite={first} />
      </I18nProvider>,
    );
    await waitFor(() => expect(followed).not.toBeNull());
    rerender(
      <I18nProvider initial="en">
        <ForwardedOriginal token="t-original" fromAccount="acc-2" onWrite={now} />
      </I18nProvider>,
    );

    await act(async () =>
      followed?.(aLink({ name: "m-1", url: "mailto:kappa@example.net", host: "", mailto: true })),
    );

    await waitFor(() => expect(now).toHaveBeenCalledTimes(1));
    expect(now.mock.calls[0][0].fromAccount).toBe("acc-2");
    expect(first).not.toHaveBeenCalled();
  });

  it("asks about a link to a page followed in it, even where mail links open a message", async () => {
    const onWrite = vi.fn();
    render(
      <I18nProvider initial="en">
        <ForwardedOriginal token="t-original" fromAccount="acc-2" onWrite={onWrite} />
      </I18nProvider>,
    );
    await waitFor(() => expect(followed).not.toBeNull());

    await act(async () => followed?.(aLink()));

    expect(await screen.findByRole("dialog")).toBeTruthy();
    expect(writingFrom).not.toHaveBeenCalled();
    expect(onWrite).not.toHaveBeenCalled();
  });

  it("lets go of the frame's body once it is gone", async () => {
    const { unmount } = show();
    await waitFor(() =>
      expect(screen.getByTitle("Forwarded message").getAttribute("src")).toBe(
        "lyomsg://localhost/b-1",
      ),
    );

    unmount();

    await waitFor(() => expect(closing).toHaveBeenCalledWith("b-1"));
  });

  it("lets go of a body that arrives after it has gone", async () => {
    let answer: (opened: MessageBodyDto) => void = () => {};
    drawing.mockReturnValue(
      new Promise((resolve) => {
        answer = resolve;
      }),
    );
    const { unmount } = show();
    await waitFor(() => expect(drawing).toHaveBeenCalled());

    unmount();
    await act(async () => answer(body({ name: "b-late" })));

    await waitFor(() => expect(closing).toHaveBeenCalledWith("b-late"));
  });
});
