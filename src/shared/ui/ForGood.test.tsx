import {
  act,
  fireEvent,
  render,
  renderHook,
  screen,
  waitFor,
} from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { I18nProvider } from "@/shared/i18n";

import { ForGood } from "./ForGood";
import { useAnyQuestionUp, useForGood } from "./useForGood";

/**
 * A window holding one question and the button the person was on when it was asked. The question
 * can be taken off the screen while the window stays, as a list that has emptied takes it.
 */
function Asking({
  onReady,
  shown = true,
}: {
  onReady: (ask: (count: number) => Promise<boolean>) => void;
  shown?: boolean;
}) {
  const forGood = useForGood();
  onReady(forGood.ask);
  return (
    <>
      <button type="button">Where the person was</button>
      {shown && (
        <ForGood
          asking={forGood.asking}
          onAnswer={forGood.onAnswer}
          onClosed={forGood.onClosed}
        />
      )}
    </>
  );
}

function asking() {
  let ask: (count: number) => Promise<boolean> = () => Promise.resolve(false);
  const drawn = (shown: boolean) => (
    <I18nProvider initial="en">
      <Asking onReady={(given) => (ask = given)} shown={shown} />
    </I18nProvider>
  );
  const view = render(drawn(true));
  return {
    ask: (count: number) => ask(count),
    takenOff: () => view.rerender(drawn(false)),
  };
}

describe("the question asked before deleting for good", () => {
  it("names how many, starts on keeping them, and answers no when that is the answer", async () => {
    const { ask } = asking();
    let answer: boolean | null = null;

    act(() => {
      void ask(3).then((given) => (answer = given));
    });

    expect(
      await screen.findByRole("alertdialog", {
        name: "Delete these 3 messages for good?",
      }),
    ).toBeTruthy();
    expect(document.activeElement?.textContent).toBe("Cancel");
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));

    await waitFor(() => expect(answer).toBe(false));
  });

  it("answers yes once, and gives the focus back to what had it", async () => {
    const { ask } = asking();
    const was = screen.getByRole("button", { name: "Where the person was" });
    act(() => was.focus());
    let answers = 0;
    let answer: boolean | null = null;

    act(() => {
      void ask(1).then((given) => {
        answers += 1;
        answer = given;
      });
    });
    fireEvent.click(
      await screen.findByRole("button", { name: "Delete for good" }),
    );

    await waitFor(() => expect(answer).toBe(true));
    expect(answers).toBe(1);
    await waitFor(() => expect(document.activeElement).toBe(was));
  });

  it("answers a second question no while one is up, and says a question is up while it is", async () => {
    const { ask } = asking();
    const up = renderHook(() => useAnyQuestionUp());
    expect(up.result.current).toBe(false);

    let second: boolean | null = null;
    act(() => {
      void ask(2);
      void ask(5).then((given) => (second = given));
    });

    await waitFor(() => expect(second).toBe(false));
    expect(up.result.current).toBe(true);
    expect(
      screen.getByRole("alertdialog", {
        name: "Delete these 2 messages for good?",
      }),
    ).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await waitFor(() => expect(up.result.current).toBe(false));
  });

  it("answers no when it is taken off the screen unanswered, while whoever asked stays", async () => {
    const { ask, takenOff } = asking();
    let answer: boolean | null = null;
    act(() => {
      void ask(1).then((given) => (answer = given));
    });
    await screen.findByRole("alertdialog");

    takenOff();

    await waitFor(() => expect(answer).toBe(false));
  });
});
