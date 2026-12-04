import { useState, type DragEvent } from "react";

import { folderBadge, folderName } from "@/entities/folder";
import { isSameMailbox, type Mailbox } from "@/entities/mailbox";
import type { Translator } from "@/shared/i18n";
import type { FolderDto } from "@/shared/ipc/generated/FolderDto";
import {
  CARRYING_MAIL,
  carriedMail,
  putMailDown,
} from "@/shared/ui/carriedMail";
import {
  ContextMenu,
  ContextMenuTrigger,
} from "@/shared/ui/primitives/context-menu";
import { landingMark } from "./dropping";
import { FolderMenu, type FolderPanel } from "./FolderMenu";
import { Row } from "./Row";

/**
 * One folder of an account: its row, its menu, and mail dropped on it from the list.
 *
 * A drop is taken where the list says what it carries may be filed here, which is where the row's
 * Move To in the list would offer this folder, and it is filed the way that Move To files it.
 *
 * The panels its menu opens are the account's to draw, not the row's: a folder deleted on the
 * server while its panel is up leaves the sidebar, and the panel has to stay to say why.
 */
export function FolderRow({
  accountId,
  folder,
  depth,
  selected,
  onSelect,
  onArrange,
  t,
}: {
  accountId: string;
  folder: FolderDto;
  depth: 0 | 2;
  selected: Mailbox | null;
  onSelect: (mailbox: Mailbox) => void;
  /** Opens the panel chosen from the folder's menu. */
  onArrange: (panel: FolderPanel) => void;
  t: Translator;
}) {
  const [taking, setTaking] = useState(false);
  const mailbox: Mailbox = {
    kind: "folder",
    accountId,
    folderId: folder.folderId,
    role: folder.role,
  };
  const name = folderName(folder, t);

  /** Whether what the pointer carries is mail that may be filed here. */
  const takes = (event: DragEvent) =>
    event.dataTransfer.types.includes(CARRYING_MAIL) &&
    (carriedMail()?.into.includes(folder.folderId) ?? false);

  return (
    <ContextMenu>
      <ContextMenuTrigger
        className={`block ${landingMark(taking ? "into" : null)}`}
        onDragOver={(event) => {
          if (!takes(event)) return;
          // Held here, so the sidebar does not take it for a drag over nothing, and refused by
          // default, which is what makes a drop possible at all.
          event.stopPropagation();
          event.preventDefault();
          event.dataTransfer.dropEffect = "move";
          setTaking(true);
        }}
        onDragLeave={(event) => {
          // Into the row's own button is still over the row.
          if (
            event.relatedTarget instanceof Node &&
            event.currentTarget.contains(event.relatedTarget)
          )
            return;
          setTaking(false);
        }}
        onDrop={(event) => {
          setTaking(false);
          const mail = carriedMail();
          if (!takes(event) || mail === null) return;
          event.preventDefault();
          event.stopPropagation();
          // Put down before it is filed: the row it came from may leave the list with it, and a
          // row that is gone never says its drag has ended.
          putMailDown();
          mail.fileInto(folder.folderId);
        }}
      >
        <Row
          label={name}
          badge={folderBadge(folder)}
          depth={depth}
          selected={selected !== null && isSameMailbox(selected, mailbox)}
          onSelect={() => onSelect(mailbox)}
          t={t}
        />
      </ContextMenuTrigger>
      <FolderMenu
        name={name}
        canBeChanged={folder.canBeChanged}
        onChoose={onArrange}
        t={t}
      />
    </ContextMenu>
  );
}
