import type { ReactNode } from "react";

/** The line a panel shows when what it asked for was not done, in the panel's own words. */
export function RefusalLine({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="text-sm break-words text-destructive">
      {children}
    </p>
  );
}
