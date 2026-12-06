import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { SignInDto } from "@/shared/ipc/generated/SignInDto";

import { useAccountSteps } from "./useAccountSteps";

vi.mock("@/shared/ipc/client", async () => {
  const actual = await vi.importActual<typeof import("@/shared/ipc/client")>(
    "@/shared/ipc/client",
  );
  return { ...actual, signInOffered: vi.fn() };
});

const client = await import("@/shared/ipc/client");
const offered = vi.mocked(client.signInOffered);

beforeEach(() => {
  offered.mockReset();
});

/** The steps, once the build has said what it offers: `answer` is what the core says. */
async function steps(answer: Promise<SignInDto[]>) {
  offered.mockReturnValue(answer);
  const view = renderHook(() => useAccountSteps());
  // The window hears the answer a turn after it lands; this waits for that turn.
  await act(async () => {
    await answer.catch(() => {});
  });
  return view;
}

describe("the screens of adding an account", () => {
  it("open on where the mail is in a build that signs in to a provider, with no way back from it", async () => {
    const { result } = await steps(Promise.resolve<SignInDto[]>(["google"]));

    act(() => result.current.open(false));

    expect(result.current.step).toBe("choose");
    expect(result.current.offered).toEqual(["google"]);
    expect(result.current.back(false)).toBeNull();
  });

  it("walk back from the long form to the first questions, and from those to where the mail is", async () => {
    const { result } = await steps(Promise.resolve<SignInDto[]>(["google"]));
    act(() => result.current.open(false));
    act(() => result.current.setStep("settings"));

    act(() => result.current.back(false)?.());
    expect(result.current.step).toBe("start");

    act(() => result.current.back(false)?.());
    expect(result.current.step).toBe("choose");
  });

  it("open on the first questions in a build that signs in to nobody, with no way back from them", async () => {
    const { result } = await steps(Promise.resolve<SignInDto[]>([]));

    act(() => result.current.open(false));

    expect(result.current.step).toBe("start");
    expect(result.current.back(false)).toBeNull();
  });

  it("take a core that cannot say what it offers as one that offers nothing", async () => {
    const { result } = await steps(
      Promise.reject(new Error("the bridge is down")),
    );

    act(() => result.current.open(false));

    expect(result.current.step).toBe("start");
    expect(result.current.offered).toEqual([]);
  });

  it("offer only ways through the browser, whatever else the core names", async () => {
    const { result } = await steps(Promise.resolve<SignInDto[]>(["password", "google"]));

    expect(result.current.offered).toEqual(["google"]);
  });

  it("open an account already here on its own screen, with no way back to adding one", async () => {
    const { result } = await steps(Promise.resolve<SignInDto[]>(["google"]));

    act(() => result.current.open(true));

    expect(result.current.step).toBe("settings");
    expect(result.current.back(true)).toBeNull();
  });

  it("ask the core once, however often the screen is opened", async () => {
    const { result, rerender } = await steps(
      Promise.resolve<SignInDto[]>(["google"]),
    );

    act(() => result.current.open(false));
    rerender();
    act(() => result.current.open(true));

    expect(offered).toHaveBeenCalledTimes(1);
  });
});
