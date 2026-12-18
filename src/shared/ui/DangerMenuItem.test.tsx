import { fireEvent, render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { describe, expect, it } from "vitest";

import { DangerMenuItem } from "@/shared/ui/DangerMenuItem";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
} from "@/shared/ui/primitives/context-menu";

function menuWith(item: ReactNode) {
  render(
    <ContextMenu>
      <ContextMenuTrigger>Projects</ContextMenuTrigger>
      <ContextMenuContent>{item}</ContextMenuContent>
    </ContextMenu>,
  );
  fireEvent.contextMenu(screen.getByText("Projects"));
  return screen.getByRole("menuitem");
}

describe("DangerMenuItem", () => {
  it("keeps its words red and is lit as every other item is, with no wash of its red", () => {
    const item = menuWith(<DangerMenuItem>Delete</DangerMenuItem>);
    const classes = item.className.split(" ");

    expect(item.getAttribute("data-variant")).toBe("destructive");
    expect(classes).toEqual(
      expect.arrayContaining([
        "data-[variant=destructive]:text-destructive",
        "data-[variant=destructive]:focus:bg-accent",
        "dark:data-[variant=destructive]:focus:bg-accent",
      ]),
    );
    expect(classes.filter((one) => one.includes("bg-destructive"))).toEqual([]);
  });

  it("keeps what it is given, and does what it is chosen for", () => {
    let chosen = 0;
    const item = menuWith(
      <DangerMenuItem className="gap-3" onSelect={() => (chosen += 1)}>
        Delete
      </DangerMenuItem>,
    );

    expect(item.className.split(" ")).toContain("gap-3");
    fireEvent.click(item);
    expect(chosen).toBe(1);
  });
});
