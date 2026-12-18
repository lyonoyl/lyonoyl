import type { ComponentProps } from "react";

import { cn } from "@/shared/ui/cn";
import { ContextMenuItem } from "@/shared/ui/primitives/context-menu";

/**
 * A menu item that does damage: its words in red, lit as every other item is lit. The item as
 * shadcn ships it lights a red one with a wash of its own red, and on that wash no red of any
 * palette reads: the wash grows lighter as the red does, and in the dark it stays under 4.5:1
 * however light the red is taken. What is passed here replaces the wash, and the item keeps the
 * rest of its red.
 */
export function DangerMenuItem({
  className,
  ...props
}: Omit<ComponentProps<typeof ContextMenuItem>, "variant">) {
  return (
    <ContextMenuItem
      variant="destructive"
      className={cn(LIT_AS_ANY, className)}
      {...props}
    />
  );
}

const LIT_AS_ANY =
  "data-[variant=destructive]:focus:bg-accent dark:data-[variant=destructive]:focus:bg-accent";
