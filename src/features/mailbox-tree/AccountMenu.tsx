import { useRef } from "react";

import type { AccountGroupDto } from "@/shared/ipc/generated/AccountGroupDto";
import type { AccountNodeDto } from "@/shared/ipc/generated/AccountNodeDto";
import { placeAccountInGroup } from "@/shared/ipc/client";
import { inOrderOfNames } from "@/entities/group";
import { useI18n, type Translator } from "@/shared/i18n";
import {
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuLabel,
  ContextMenuRadioGroup,
  ContextMenuRadioItem,
  ContextMenuSeparator,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
} from "@/shared/ui/primitives/context-menu";
import type { Carried, DropTarget, Landing } from "./dropping";

/** A drag in progress: what is being carried, and where a drop would land. */
type Dragging = {
  carried: Carried | null;
  /** Where a drop would land now, which is what the rows draw. */
  over: Landing | null;
  start: (carried: Carried) => void;
  /**
   * Says where a drop on this row would land, given where the pointer is on it, and shows it.
   * Answers whether the row takes the drop at all: one that would change nothing takes none.
   */
  hover: (target: DropTarget, fraction: number | null) => boolean;
  /** The pointer is over nothing that takes a drop, so nothing is shown landing. */
  away: () => void;
  /** Drops what is carried where it was last shown landing. */
  drop: () => void;
  end: () => void;
};

/**
 * Moves one account inside the run it is drawn in, and answers with the run's new order.
 *
 * `null` where there is nowhere to go, which is the first account asked to go up and the last
 * asked to go down. Plain arithmetic over a list rather than anything about the sidebar: it is the
 * same answer for a drag and for a menu entry, and two of it would be a drag that puts a row
 * somewhere the keyboard cannot.
 */
export function movedWithin(
  run: string[],
  accountId: string,
  to: number,
): string[] | null {
  const from = run.indexOf(accountId);
  if (from < 0 || to < 0 || to >= run.length || to === from) return null;

  const ordered = [...run];
  const [carried] = ordered.splice(from, 1);
  ordered.splice(to, 0, carried);
  return ordered;
}

/**
 * What can be done to an account, on the row that names it.
 *
 * On the second button rather than the first: the first selects the account, and a menu that took
 * that gesture would leave no way to open the mailbox it is a menu for. Everything here already
 * exists somewhere else in the window — this is the short way to it from the row itself, and
 * nothing in it does work of its own.
 *
 * Removing an account is not here. It is one press away, inside the account's own screen, where
 * the sentence explaining what goes with it is already written; a second way to do it would be a
 * second place for that sentence to fall out of step with what actually happens.
 */
export type AccountActions = {
  groups: AccountGroupDto[];
  /**
   * Puts this account, or this group, one place earlier or later among the ones drawn beside it.
   *
   * Answers whether there was anywhere to go: the first account has no place above it, and a
   * menu entry that does nothing is worse than one that is not offered.
   */
  move: (id: string, by: -1 | 1) => void;
  /** Whether there is anywhere to go that way, which is what greys the entry out. */
  canMove: (id: string, by: -1 | 1) => boolean;
  /** Everything a drag needs, held in the tree because a run is what a drag moves within. */
  drag: Dragging;
  /** Read this one account now. */
  sync: (account: AccountNodeDto) => void;
  /** Open the account's own screen, which is also where it is removed. */
  settings: (accountId: string) => void;
  /** The same screen, opened to sign the account in again where it is no longer let in. */
  signInAgain: (accountId: string) => void;
  /** Its group changed, so the sidebar reads itself again. */
  regrouped: () => void;
  /**
   * A folder of it was made, renamed or deleted, or the server's answer to such a change showed
   * the sidebar behind it. The sidebar and the list read the folders again, and the account is
   * read again at once: what moved with the folder — the folders inside one renamed or deleted, the
   * messages one deleted held — settles now rather than at the next pass.
   */
  foldersChanged: (account: AccountNodeDto) => void;
};

export function AccountMenu({
  account,
  actions,
  onNewFolder,
  t,
}: {
  account: AccountNodeDto;
  actions: AccountActions;
  /** Opens the panel making a folder in this account, once the menu has closed. */
  onNewFolder: () => void;
  t: Translator;
}) {
  const { groups } = actions;
  /**
   * Whether a new folder was chosen, its panel opened once the menu has closed and given the focus
   * back: opened at the press, the panel's field had the focus taken from it by the menu on its way
   * out.
   */
  const making = useRef(false);
  const { language } = useI18n();
  const email = account.email;
  const holding =
    groups.find((group) => group.accounts.includes(account.accountId))?.id ??
    NO_GROUP;

  return (
    <ContextMenuContent
      aria-label={t("account.menuFor", { email })}
      onCloseAutoFocus={() => {
        if (!making.current) return;
        making.current = false;
        onNewFolder();
      }}
    >
      <ContextMenuItem onSelect={() => actions.sync(account)}>
        {t("account.getMail")}
      </ContextMenuItem>
      <ContextMenuItem
        onSelect={() => {
          making.current = true;
        }}
      >
        {t("account.newFolder")}
      </ContextMenuItem>

      {/* Offered only where there is somewhere to move to. A submenu whose one entry is "not in a
          group" is a control that cannot change anything. */}
      {groups.length > 0 && (
        <ContextMenuSub>
          <ContextMenuSubTrigger className="rtl:[&>svg:last-child]:ml-0 rtl:[&>svg:last-child]:mr-auto rtl:[&>svg:last-child]:-scale-x-100">
            {t("account.moveToGroup")}
          </ContextMenuSubTrigger>
          <ContextMenuSubContent>
            <ContextMenuRadioGroup
              value={holding}
              onValueChange={(chosen) => {
                if (chosen === holding) return;
                void placeAccountInGroup(
                  account.accountId,
                  chosen === NO_GROUP ? null : chosen,
                )
                  .then(actions.regrouped)
                  .catch(() => {
                    // The sidebar keeps showing where the account actually is. Saying it moved
                    // when it did not is the one answer worse than not moving it.
                  });
              }}
            >
              <ContextMenuRadioItem value={NO_GROUP}>
                {t("account.noGroup")}
              </ContextMenuRadioItem>
              <ContextMenuSeparator />
              {inOrderOfNames(groups, language).map((group) => (
                <ContextMenuRadioItem key={group.id} value={group.id}>
                  <span dir="auto">{group.name}</span>
                </ContextMenuRadioItem>
              ))}
            </ContextMenuRadioGroup>
          </ContextMenuSubContent>
        </ContextMenuSub>
      )}

      <ContextMenuSeparator />

      {/* The same move a drag makes. Here as well because a drag is a thing only a mouse can do,
          and the order of somebody's mailboxes is not a mouse-only setting. */}
      <ContextMenuItem
        disabled={!actions.canMove(account.accountId, -1)}
        onSelect={() => actions.move(account.accountId, -1)}
      >
        {t("account.moveUp")}
      </ContextMenuItem>
      <ContextMenuItem
        disabled={!actions.canMove(account.accountId, 1)}
        onSelect={() => actions.move(account.accountId, 1)}
      >
        {t("account.moveDown")}
      </ContextMenuItem>

      <ContextMenuSeparator />
      <ContextMenuLabel className="sr-only">{email}</ContextMenuLabel>
      <ContextMenuItem onSelect={() => actions.settings(account.accountId)}>
        {t("account.openSettings")}
      </ContextMenuItem>
    </ContextMenuContent>
  );
}

/** Stands for "no group" in the radio group, where a value has to be a string. */
const NO_GROUP = "\u0000none";
