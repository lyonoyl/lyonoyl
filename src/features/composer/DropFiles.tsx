import { useRef, useState, type DragEvent, type ReactNode } from "react";

import { carriesFiles, whatWasDropped, type Dropped } from "./dropped";

/**
 * Takes files dropped anywhere over what it holds, and says so while they are held over it.
 *
 * Files from outside alone: text, and what the window drags inside itself, go by untouched. Files
 * are answered for even while none may be taken, since a file dropped on a field and answered for
 * by nobody has its whole path written into that field by the engine.
 */
export function DropFiles({
  takes,
  hint,
  onFiles,
  children,
}: {
  /** Whether files may be dropped now. */
  takes: boolean;
  /** What is said over everything here while files are held over it. */
  hint: string;
  onFiles: (dropped: Promise<Dropped[]>) => void;
  children: ReactNode;
}) {
  const [over, setOver] = useState(false);
  /** What the files were last carried onto in here. */
  const onto = useRef<EventTarget | null>(null);

  /** Says whether files may be dropped, each time it is asked: an answer left out is a refusal. */
  function answer(event: DragEvent) {
    if (!carriesFiles(event.dataTransfer)) return;
    event.preventDefault();
    event.dataTransfer.dropEffect = takes ? "copy" : "none";
    setOver(takes);
  }

  return (
    <div
      // As tall as what it holds and never shorter than the pane it fills: held to the pane's own
      // height in a low window, the text of the message would run under the button after it.
      className="relative flex w-full shrink-0 grow flex-col"
      onDragEnter={(event) => {
        onto.current = event.target;
        answer(event);
      }}
      onDragOver={answer}
      onDragLeave={(event) => {
        // What is carried from one thing in here onto another enters the second before it leaves
        // the first. What it went onto is not asked of the event, where WebKit never says.
        if (event.target === onto.current) setOver(false);
      }}
      onDrop={(event) => {
        setOver(false);
        if (!carriesFiles(event.dataTransfer)) return;
        event.preventDefault();
        if (takes) onFiles(whatWasDropped(event.dataTransfer));
      }}
    >
      {children}
      {over && (
        // Over everything and under the pointer, a message passed on beneath the text included: the
        // frame it is drawn in would keep the drag to itself. The words stay halfway down what is
        // seen of a message taller than the window.
        <div className="absolute inset-3 z-20 rounded-lg border-2 border-dashed border-primary bg-background/90 px-6 text-center text-lg font-semibold">
          <p className="sticky top-1/2">{hint}</p>
        </div>
      )}
    </div>
  );
}
