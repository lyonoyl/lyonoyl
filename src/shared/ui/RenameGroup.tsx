import { useState } from "react";

import { LONGEST_GROUP_NAME } from "@/entities/group";
import { useTranslation } from "@/shared/i18n";
import { NameField } from "@/shared/ui/NameField";
import { Panel } from "@/shared/ui/Panel";
import { RefusalLine } from "@/shared/ui/RefusalLine";
import { useOneAnswer } from "@/shared/ui/useOneAnswer";
import { Button } from "@/shared/ui/primitives/button";
import { SendButton } from "@/shared/ui/SendButton";

/**
 * Renaming a group: its name in the field, to be typed over, and nothing asked of the core while
 * the field is blank. A name left as it was closes the panel, since there is nothing to keep.
 */
export function RenameGroup({
  name,
  onRename,
  onClose,
}: {
  /** The name the group has now. */
  name: string;
  /** Asks for the new name, and answers whether the group now carries it. */
  onRename: (name: string) => Promise<boolean>;
  onClose: () => void;
}) {
  const t = useTranslation();
  const [typed, setTyped] = useState(name);
  const { busy, refused, send } = useOneAnswer(onClose);
  const named = typed.trim() !== "";
  const ready = named && !busy;

  return (
    <Panel
      title={t("group.renameTitle")}
      busy={busy}
      onCancel={onClose}
      onSubmit={() => {
        if (!ready) return;
        if (typed.trim() === name) {
          onClose();
          return;
        }
        send(() => onRename(typed));
      }}
    >
      <NameField
        label={t("group.renameName")}
        value={typed}
        onChange={setTyped}
        longest={LONGEST_GROUP_NAME}
      />
      {refused && <RefusalLine>{t("group.renameNotSaved")}</RefusalLine>}
      <div className="flex gap-2">
        <SendButton ready={named} waiting={busy}>
          {t("group.rename")}
        </SendButton>
        <Button type="button" variant="ghost" disabled={busy} onClick={onClose}>
          {t("group.renameCancel")}
        </Button>
      </div>
    </Panel>
  );
}
