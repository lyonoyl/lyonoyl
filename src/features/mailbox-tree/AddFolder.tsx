import { useId, useState } from "react";

import { LONGEST_FOLDER_NAME } from "@/entities/folder";
import { useTranslation } from "@/shared/i18n";
import { makeFolder } from "@/shared/ipc/client";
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
 * Making a folder in an account: a name, and nothing asked of the server while it is blank.
 *
 * The folder is made on the account's server, so every device reading the account has it, and the
 * panel stays until the server has answered: once asked, it can be neither cancelled nor left, and
 * a line says the server is being asked. A refusal is said in the panel in its own words, with
 * what was typed left to try again with.
 */
export function AddFolder({
  accountId,
  email,
  signsIn,
  onChanged,
  onReconnect,
  onClose,
}: {
  accountId: string;
  /** The address of the account it is made in, which the panel names. */
  email: string;
  /** How the account signs in, which decides what signing it in again is called. */
  signsIn: SignInDto;
  /**
   * Called once the folder is made, or once the server's answer shows the sidebar is behind it,
   * so the sidebar reads the folders again.
   */
  onChanged: () => void;
  /** Closes the panel and asks for the account's password again. */
  onReconnect: () => void;
  onClose: () => void;
}) {
  const t = useTranslation();
  const where = useId();
  const [typed, setTyped] = useState("");
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  const { busy, refused, send } = useOneAnswer(onClose);
  const named = typed.trim() !== "";
  const ready = named && !busy;

  return (
    <Panel
      title={t("folder.addTitle")}
      describedBy={where}
      busy={busy}
      onCancel={onClose}
      onSubmit={() => {
        if (!ready) return;
        send(() =>
          makeFolder(accountId, typed).then(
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
      <p id={where} className="text-sm break-words text-muted-foreground">
        {t("folder.addIn", { account: email })}
      </p>
      <NameField
        label={t("folder.addName")}
        value={typed}
        onChange={setTyped}
        placeholder={t("folder.addPlaceholder")}
        longest={LONGEST_FOLDER_NAME}
      />
      {refused && refusal !== null && (
        <FolderRefusal refusal={refusal} onReconnect={onReconnect} />
      )}
      <div className="flex flex-wrap items-center gap-2">
        <SendButton ready={named} waiting={busy}>
          {t("folder.add")}
        </SendButton>
        <Button type="button" variant="ghost" disabled={busy} onClick={onClose}>
          {t("folder.addCancel")}
        </Button>
        <WorkingLine now={busy ? t("folder.addingNow") : null} />
      </div>
    </Panel>
  );
}
