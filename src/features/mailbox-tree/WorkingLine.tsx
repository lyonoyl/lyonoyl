import { Loader2 } from "lucide-react";

/**
 * What a folder's panel says while the mail server is being asked, with something moving beside
 * it. Reaching a server and waiting behind a read of the account can take as long as both take,
 * and a panel whose only sign is a greyed button reads as one that froze.
 *
 * The line is there before it says anything, so a screen reader hears the words when they come:
 * a live region drawn together with its words is one it may never read out.
 */
export function WorkingLine({ now }: { now: string | null }) {
  return (
    <span
      role="status"
      className="flex items-center gap-2 text-sm text-muted-foreground"
    >
      {now !== null && (
        <>
          <Loader2
            aria-hidden="true"
            className="size-4 shrink-0 animate-spin motion-reduce:animate-none"
          />
          {now}
        </>
      )}
    </span>
  );
}
