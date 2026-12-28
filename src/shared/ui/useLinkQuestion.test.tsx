import { act, renderHook, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { LinkAsked } from "@/shared/ipc/generated/LinkAsked";

import { useLinkQuestion } from "./useLinkQuestion";

vi.mock("@/shared/ipc/client", () => ({ openLink: vi.fn() }));

const client = await import("@/shared/ipc/client");
const opening = vi.mocked(client.openLink);

const LINK: LinkAsked = {
  name: "held-1",
  host: "example.com",
  hostAsWritten: null,
  url: "https://example.com/",
  tagsRemoved: 0,
  says: null,
  alwaysAsked: false,
  mailto: false,
};

/** One whose words name another site than the one it leads to. */
const PRETENDS: LinkAsked = {
  ...LINK,
  name: "held-2",
  says: "example.net",
  alwaysAsked: true,
};

/** What becomes of links while the settings say this about asking. */
function under(askBeforeLinks: boolean) {
  return renderHook(({ asks }) => useLinkQuestion(asks), {
    initialProps: { asks: askBeforeLinks },
  });
}

beforeEach(() => {
  opening.mockReset();
  opening.mockResolvedValue(undefined);
});

describe("what becomes of a link somebody followed", () => {
  it("asks about it, and says that asking can be turned off", () => {
    const { result } = under(true);

    act(() => result.current.follow(LINK));

    expect(result.current.asked).toEqual({
      link: LINK,
      failed: false,
      canBeTurnedOff: true,
    });
    expect(opening).not.toHaveBeenCalled();
  });

  it("opens it at once, and asks nothing, with the question turned off", async () => {
    const { result } = under(false);

    act(() => result.current.follow(LINK));

    await waitFor(() => expect(opening).toHaveBeenCalledTimes(1));
    expect(opening).toHaveBeenCalledWith("held-1");
    expect(result.current.asked).toBeNull();
  });

  it.each([true, false])(
    "asks about one that pretends whatever the settings say, and offers no way to turn that off: %s",
    async (asks) => {
      const { result } = under(asks);

      act(() => result.current.follow(PRETENDS));
      await act(async () => {});

      expect(result.current.asked).toEqual({
        link: PRETENDS,
        failed: false,
        canBeTurnedOff: false,
      });
      expect(opening).not.toHaveBeenCalled();
    },
  );

  it("says so where one opened unasked could not be opened, so it can be tried again", async () => {
    opening.mockRejectedValue(new Error("no"));
    const { result } = under(false);

    act(() => result.current.follow(LINK));

    await waitFor(() =>
      expect(result.current.asked).toEqual({
        link: LINK,
        failed: true,
        canBeTurnedOff: false,
      }),
    );
  });

  it("never puts one that could not be opened in place of the question already up", async () => {
    // Somebody is about to answer about another address: the panel must not change under the press.
    let refuse = () => {};
    opening.mockReturnValue(
      new Promise((_, reject) => {
        refuse = () => reject(new Error("no"));
      }),
    );
    const { result } = under(false);
    act(() => result.current.follow(LINK));
    act(() => result.current.follow(PRETENDS));

    await act(async () => refuse());

    expect(result.current.asked?.link).toBe(PRETENDS);
    expect(result.current.asked?.failed).toBe(false);
  });

  it("goes by the setting as it stands when the link is followed, and is set up once", async () => {
    const { result, rerender } = under(true);
    const followed = result.current.follow;

    rerender({ asks: false });
    act(() => result.current.follow(LINK));
    await waitFor(() => expect(opening).toHaveBeenCalledTimes(1));
    expect(result.current.asked).toBeNull();

    rerender({ asks: true });
    act(() => result.current.follow(LINK));
    expect(result.current.asked).not.toBeNull();
    expect(result.current.follow).toBe(followed);
  });

  it("is over once answered, and stays up saying so where opening failed", () => {
    const { result } = under(true);
    act(() => result.current.follow(LINK));

    act(() => result.current.onFailed());
    expect(result.current.asked).toEqual({
      link: LINK,
      failed: true,
      canBeTurnedOff: true,
    });

    act(() => result.current.onCancel());
    expect(result.current.asked).toBeNull();

    // Answered already: a failure that arrives after it brings nothing back.
    act(() => result.current.onFailed());
    expect(result.current.asked).toBeNull();
  });
});
