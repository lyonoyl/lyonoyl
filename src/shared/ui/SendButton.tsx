import type { ComponentProps } from "react";

import { Button } from "@/shared/ui/primitives/button";

/**
 * The button a panel sends what it asks with.
 *
 * Until what is typed can be sent it is disabled, as any other. While the answer is on its way it
 * says it cannot be pressed and a press does nothing, but it stays enabled: a button disabled under
 * the focus of whoever pressed it drops the focus to the document, out of the panel, and the next
 * key goes to whatever is behind it.
 */
export function SendButton({
  ready,
  waiting,
  ...rest
}: Omit<ComponentProps<typeof Button>, "type" | "disabled"> & {
  /** Whether what the panel asks is complete enough to send. */
  ready: boolean;
  /** Whether the answer to what was sent is still on its way. */
  waiting: boolean;
}) {
  return (
    <Button
      {...rest}
      type="submit"
      disabled={!ready}
      aria-disabled={waiting || undefined}
      className="aria-disabled:pointer-events-none aria-disabled:opacity-50"
    />
  );
}
