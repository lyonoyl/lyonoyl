import { act, cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { MailLinkDto } from "@/shared/ipc/generated/MailLinkDto";
import { MailLinksArriving } from "./MailLinksArriving";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return {
    ...actual,
    onMailLinkArrived: vi.fn(),
    takeArrivedMailLink: vi.fn(),
  };
});

const client = await import("@/shared/ipc/client");
const listening = vi.mocked(client.onMailLinkArrived);
const taking = vi.mocked(client.takeArrivedMailLink);

/** What the core calls when the system hands a link over, once the window listens. */
let handedOver: (() => void) | null = null;
const stopped = vi.fn();

const LINK: MailLinkDto = {
  to: ["zeta@example.com"],
  cc: [],
  bcc: [],
  subject: "Hello",
  body: "",
};

beforeEach(() => {
  handedOver = null;
  stopped.mockReset();
  listening.mockReset();
  listening.mockImplementation(async (handler) => {
    handedOver = handler;
    return stopped;
  });
  taking.mockReset();
  taking.mockResolvedValue(null);
});

afterEach(cleanup);

describe("MailLinksArriving", () => {
  it("opens a message for a link handed over before the window listened, from no account in particular", async () => {
    taking.mockResolvedValueOnce(LINK);
    const onArrived = vi.fn();
    render(<MailLinksArriving onArrived={onArrived} />);

    await waitFor(() => expect(onArrived).toHaveBeenCalledTimes(1));
    expect(onArrived).toHaveBeenCalledWith({
      to: "zeta@example.com",
      cc: "",
      bcc: "",
      subject: "Hello",
      body: "",
      answering: null,
      chain: [],
      fromAccount: null,
    });
  });

  it("opens nothing when nothing was handed over", async () => {
    const onArrived = vi.fn();
    render(<MailLinksArriving onArrived={onArrived} />);

    await waitFor(() => expect(taking).toHaveBeenCalledTimes(1));
    await act(async () => {});
    expect(onArrived).not.toHaveBeenCalled();
  });

  it("opens a message for each link handed over while it listens", async () => {
    const onArrived = vi.fn();
    render(<MailLinksArriving onArrived={onArrived} />);
    await waitFor(() => expect(taking).toHaveBeenCalledTimes(1));

    taking.mockResolvedValueOnce(LINK);
    await act(async () => handedOver?.());
    await waitFor(() => expect(onArrived).toHaveBeenCalledTimes(1));

    taking.mockResolvedValueOnce({ ...LINK, subject: "Again" });
    await act(async () => handedOver?.());
    await waitFor(() => expect(onArrived).toHaveBeenCalledTimes(2));
    expect(onArrived.mock.calls[1][0].subject).toBe("Again");
  });

  it("still takes the link already handed over when it cannot listen", async () => {
    listening.mockRejectedValue(new Error("no events here"));
    taking.mockResolvedValueOnce(LINK);
    const onArrived = vi.fn();
    render(<MailLinksArriving onArrived={onArrived} />);

    await waitFor(() => expect(onArrived).toHaveBeenCalledTimes(1));
  });

  it("opens nothing when the link could not be taken", async () => {
    taking.mockRejectedValueOnce({ code: "internal", message: "", path: null });
    const onArrived = vi.fn();
    render(<MailLinksArriving onArrived={onArrived} />);

    await waitFor(() => expect(taking).toHaveBeenCalledTimes(1));
    await act(async () => {});
    expect(onArrived).not.toHaveBeenCalled();
  });

  it("stops listening once it is gone, and opens nothing for an answer that comes after", async () => {
    let answer: (link: MailLinkDto | null) => void = () => {};
    taking.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          answer = resolve;
        }),
    );
    const onArrived = vi.fn();
    const { unmount } = render(<MailLinksArriving onArrived={onArrived} />);
    await waitFor(() => expect(taking).toHaveBeenCalledTimes(1));

    unmount();
    await act(async () => answer(LINK));

    expect(stopped).toHaveBeenCalledTimes(1);
    expect(onArrived).not.toHaveBeenCalled();
  });

  it("takes nothing from the core when it is gone before it could listen", async () => {
    // Taken then, the link would be gone from the core with nothing here to open it: the next
    // window to listen would find nothing.
    let listened: (stop: () => void) => void = () => {};
    listening.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          listened = resolve;
        }),
    );
    const { unmount } = render(<MailLinksArriving onArrived={vi.fn()} />);

    unmount();
    await act(async () => listened(stopped));

    expect(stopped).toHaveBeenCalledTimes(1);
    expect(taking).not.toHaveBeenCalled();
  });

  it("takes nothing from the core when it is gone before it found it cannot listen", async () => {
    let refused: (why: Error) => void = () => {};
    listening.mockImplementationOnce(
      () =>
        new Promise((_, reject) => {
          refused = reject;
        }),
    );
    const { unmount } = render(<MailLinksArriving onArrived={vi.fn()} />);

    unmount();
    await act(async () => refused(new Error("no events here")));

    expect(taking).not.toHaveBeenCalled();
  });

  it("opens the link in whichever window draws it now", async () => {
    const first = vi.fn();
    const now = vi.fn();
    const { rerender } = render(<MailLinksArriving onArrived={first} />);
    await waitFor(() => expect(taking).toHaveBeenCalledTimes(1));
    rerender(<MailLinksArriving onArrived={now} />);

    taking.mockResolvedValueOnce(LINK);
    await act(async () => handedOver?.());

    await waitFor(() => expect(now).toHaveBeenCalledTimes(1));
    expect(first).not.toHaveBeenCalled();
    // Drawn again, it listens on: a second listener would open every link twice.
    expect(listening).toHaveBeenCalledTimes(1);
  });
});
