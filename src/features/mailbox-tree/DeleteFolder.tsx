import { useId, useState } from "react";

import { useTranslation } from "@/shared/i18n";
import { deleteFolder } from "@/shared/ipc/client";
import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";
import { NameField } from "@/shared/ui/NameField";
import { Panel } from "@/shared/ui/Panel";
import { sameName } from "@/shared/ui/sameName";
import { useOneAnswer } from "@/shared/ui/useOneAnswer";
import { Button } from "@/shared/ui/primitives/button";
import { SendButton } from "@/shared/ui/SendButton";
import type { SignInDto } from "@/shared/ipc/generated/SignInDto";
import { FolderRefusal } from "./FolderRefusal";
import { refusalOf, type Refusal } from "./refusal";
import { WorkingLine } from "./WorkingLine";

/**
 * Deleting one of the person's folders, once its name is typed.
 *
 * The server deletes the folder for good, and with it every message whose only copy is in it; a
 * message also in another folder, as every message on a server whose folders are labels, stays
 * there. The sentence above the field says so every time rather than a count, since a count read a
 * moment ago may already be wrong. A folder with others inside it is not deleted: the core asks the
 * server first, and the panel says to delete those first or rename them out of it. The name is
 * asked for because the press is the whole of the decision, and nothing brings the messages back.
 *
 * The name to type can be selected and copied into the field: one made elsewhere may hold a letter
 * no keyboard here types, and the field takes it at any length. Once the server is asked, the panel
 * stays until it answers.
 */
export function DeleteFolder({
  accountId,
  email,
  signsIn,
  folderId,
  name,
  onChanged,
  onReconnect,
  onClose,
}: {
  accountId: string;
  /** The account's address, which a refused password names. */
  email: string;
  /** How the account signs in, which decides what signing it in again is called. */
  signsIn: SignInDto;
  folderId: FolderIdDto;
  /** The name the folder has, as the sidebar shows it, which is what is typed. */
  name: string;
  /**
   * Called once the folder is gone, or once the server's answer shows the sidebar is behind it, so
   * the sidebar reads the folders again.
   */
  onChanged: () => void;
  /** Closes the panel and asks for the account's password again. */
  onReconnect: () => void;
  onClose: () => void;
}) {
  const t = useTranslation();
  const warning = useId();
  const asking = useId();
  const shown = useId();
  const [typed, setTyped] = useState("");
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  const { busy, refused, send } = useOneAnswer(onClose);
  const named = sameName(typed, name);
  const ready = named && !busy;

  return (
    <Panel
      // The name is not in the title: it stands below, on its own, where it is typed from.
      title={t("folder.deleteTitle")}
      describedBy={`${warning} ${asking} ${shown}`}
      busy={busy}
      onCancel={onClose}
      onSubmit={() => {
        if (!ready) return;
        send(() =>
          deleteFolder(accountId, folderId).then(
            () => {
              onChanged();
              return true;
            },
            (reason: unknown) => {
              const said = refusalOf(reason, email, signsIn, t);
              setRefusal(said);
              if (said.refresh) onChanged();
              return false;
            },
          ),
        );
      }}
    >
      <p id={warning} className="text-sm text-muted-foreground">
        {t("folder.deleteTakesMessages")}
      </p>
      <p id={asking} className="text-sm text-muted-foreground">
        {t("folder.deleteTypeName")}
      </p>
      {/* The name to type, set apart from the sentence asking for it so every letter of it can be
          seen. It is the folder's own name, not a sentence of ours, and runs the way its own letters
          do. */}
      <p
        id={shown}
        dir="auto"
        data-selectable=""
        className="max-w-full self-start rounded border border-border bg-muted px-1.5 py-0.5 font-mono text-xs break-all whitespace-pre-wrap"
      >
        {name}
      </p>
      <NameField
        label={t("folder.deleteName")}
        value={typed}
        onChange={setTyped}
      />
      {refused && refusal !== null && (
        <FolderRefusal refusal={refusal} onReconnect={onReconnect} />
      )}
      <div className="flex flex-wrap items-center gap-2">
        <SendButton variant="destructive" ready={named} waiting={busy}>
          {t("folder.delete")}
        </SendButton>
        <Button type="button" variant="ghost" disabled={busy} onClick={onClose}>
          {t("folder.deleteCancel")}
        </Button>
        <WorkingLine now={busy ? t("folder.deletingNow") : null} />
      </div>
    </Panel>
  );
}
