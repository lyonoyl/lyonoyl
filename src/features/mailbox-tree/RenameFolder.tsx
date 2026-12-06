import { useState } from "react";

import { LONGEST_FOLDER_NAME } from "@/entities/folder";
import { useTranslation } from "@/shared/i18n";
import { renameFolder } from "@/shared/ipc/client";
import type { FolderIdDto } from "@/shared/ipc/generated/FolderIdDto";
import { NameField } from "@/shared/ui/NameField";
import { Panel } from "@/shared/ui/Panel";
import { useOneAnswer } from "@/shared/ui/useOneAnswer";
import { Button } from "@/shared/ui/primitives/button";
import { SendButton } from "@/shared/ui/SendButton";
import type { SignInDto } from "@/shared/ipc/generated/SignInDto";
import { FolderRefusal } from "./FolderRefusal";
import { refusalOf, type Refusal } from "./refusal";
import { WorkingLine } from "./WorkingLine";

/**
 * Renaming one of the person's folders: its name in the field, to be typed over, and nothing asked
 * of the server while the field is blank. A name left as it was closes the panel, since there is
 * nothing to change. Everything in the folder stays in it, on the server and here.
 *
 * Once the server is asked, the panel stays until it answers, as the new folder's panel does.
 */
export function RenameFolder({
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
  /** The name the folder has now, as the sidebar shows it. */
  name: string;
  /**
   * Called once the folder carries the new name, or once the server's answer shows the sidebar is
   * behind it, so the sidebar reads the folders again.
   */
  onChanged: () => void;
  /** Closes the panel and asks for the account's password again. */
  onReconnect: () => void;
  onClose: () => void;
}) {
  const t = useTranslation();
  const [typed, setTyped] = useState(name);
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  const { busy, refused, send } = useOneAnswer(onClose);
  const named = typed.trim() !== "";
  const ready = named && !busy;

  return (
    <Panel
      title={t("folder.renameTitle")}
      busy={busy}
      onCancel={onClose}
      onSubmit={() => {
        if (!ready) return;
        if (typed.trim() === name.trim()) {
          onClose();
          return;
        }
        send(() =>
          renameFolder(accountId, folderId, typed).then(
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
      <NameField
        label={t("folder.renameName")}
        value={typed}
        onChange={setTyped}
        longest={LONGEST_FOLDER_NAME}
      />
      {refused && refusal !== null && (
        <FolderRefusal refusal={refusal} onReconnect={onReconnect} />
      )}
      <div className="flex flex-wrap items-center gap-2">
        <SendButton ready={named} waiting={busy}>
          {t("folder.rename")}
        </SendButton>
        <Button type="button" variant="ghost" disabled={busy} onClick={onClose}>
          {t("folder.renameCancel")}
        </Button>
        <WorkingLine now={busy ? t("folder.renamingNow") : null} />
      </div>
    </Panel>
  );
}
