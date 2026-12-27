import type { DensityDto } from "@/shared/ipc/generated/DensityDto";
import type { ListRowDto } from "@/shared/ipc/generated/ListRowDto";

import { FlagMark } from "./FlagMark";
import { insideId, ROW_HEIGHT } from "./rows";
import type { RowWords } from "./rowWords";
import type { Click } from "../choosing/usePicked";

/**
 * One message of an open conversation: indented under the row it belongs to, and shown as itself
 * rather than as a conversation — it is one message and stands for one.
 */
export function InsideRow({
  index,
  at,
  of,
  offset,
  message,
  chosen,
  density,
  dates,
  words: { noSubject, unknownSender, flagged },
  onSelect,
}: {
  /** The row it hangs under, and its place under it. */
  index: number;
  at: number;
  /** How many messages the conversation holds, which is the set a person is walking here. */
  of: number;
  offset: number;
  message: ListRowDto;
  chosen: boolean;
  density: DensityDto;
  dates: Intl.DateTimeFormat;
  words: RowWords;
  /** Clicked, with what the click held down. */
  onSelect: (index: number, at: number, how?: Click) => void;
}) {
  return (
    <div
      // A child of a listbox has to be an option, and an option is what the selection lands on:
      // the arrow keys walk into a conversation, so this carries a name the list can announce and
      // nothing inside it takes focus of its own.
      id={insideId(index, at)}
      role="option"
      aria-posinset={at + 1}
      aria-setsize={of}
      aria-selected={chosen}
      onClick={(event) => onSelect(index, at, event)}
      className={`absolute inset-x-0 flex cursor-default items-center gap-3 border-s-2 border-border/60 ps-6 pe-3 text-start animate-in fade-in slide-in-from-top-1 duration-150 motion-reduce:animate-none ${
        chosen
          ? "bg-muted forced-colors:outline-2 forced-colors:-outline-offset-2 forced-colors:outline-[Highlight] forced-colors:outline-solid"
          : "hover:bg-muted/40"
      }`}
      style={{
        transform: `translateY(${offset}px)`,
        height: `${ROW_HEIGHT[density]}px`,
      }}
    >
      <span
        dir="auto"
        // The flag stands at the end of this column, as it does on the row above.
        className={`${message.flagged ? "w-34" : "w-40"} shrink-0 truncate text-xs text-muted-foreground`}
      >
        {message.sender ?? unknownSender}
      </span>
      {/* Its own flag, whichever message of the conversation marks the row above. */}
      {message.flagged && <FlagMark said={flagged} />}
      <span
        dir="auto"
        className={`flex-1 truncate text-xs ${message.unread ? "font-semibold" : "text-muted-foreground"}`}
      >
        {message.subject ?? noSubject}
      </span>
      <time
        dateTime={new Date(message.receivedAt * 1000).toISOString()}
        className="shrink-0 text-[0.6875rem] text-muted-foreground"
      >
        {dates.format(new Date(message.receivedAt * 1000))}
      </time>
    </div>
  );
}
