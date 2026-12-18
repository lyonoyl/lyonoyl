import { useRef } from "react";

import type { Translator } from "@/shared/i18n";
import { DangerMenuItem } from "@/shared/ui/DangerMenuItem";
import {
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
} from "@/shared/ui/primitives/context-menu";

/** The panels a folder's menu opens. */
export type FolderPanel = "new" | "rename" | "delete";

/**
 * What a folder's row offers on a right click: a new folder in the same account, and for a folder
 * the person made, a new name, and deleting it once its name is typed. The inbox and the folders a
 * server marks for a purpose are offered neither, since the rest of the window files mail by them.
 *
 * A new folder is here as well as on the account's row because with one account there is no row
 * for the account: its folders are the sidebar.
 */
export function FolderMenu({
  name,
  canBeChanged,
  onChoose,
  t,
}: {
  /** The folder's name as the sidebar shows it, which the menu is named by. */
  name: string;
  canBeChanged: boolean;
  /** Opens the panel chosen, once the menu has closed. */
  onChoose: (panel: FolderPanel) => void;
  t: Translator;
}) {
  /**
   * Which panel was chosen, opened once the menu has closed and given the focus back: opened at the
   * press, the panel's field had the focus taken from it by the menu on its way out.
   */
  const chosen = useRef<FolderPanel | null>(null);

  return (
    <ContextMenuContent
      aria-label={t("folder.menuFor", { folder: name })}
      onCloseAutoFocus={() => {
        const panel = chosen.current;
        chosen.current = null;
        if (panel !== null) onChoose(panel);
      }}
    >
      <ContextMenuItem
        onSelect={() => {
          chosen.current = "new";
        }}
      >
        {t("folder.menuNew")}
      </ContextMenuItem>
      {canBeChanged && (
        <>
          <ContextMenuSeparator />
          <ContextMenuItem
            onSelect={() => {
              chosen.current = "rename";
            }}
          >
            {t("folder.menuRename")}
          </ContextMenuItem>
          <DangerMenuItem
            onSelect={() => {
              chosen.current = "delete";
            }}
          >
            {t("folder.menuDelete")}
          </DangerMenuItem>
        </>
      )}
    </ContextMenuContent>
  );
}
