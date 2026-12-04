import { useState } from "react";

import { LONGEST_GROUP_NAME } from "@/entities/group";
import { useTranslation } from "@/shared/i18n";
import { NameField } from "@/shared/ui/NameField";
import { Panel } from "@/shared/ui/Panel";
import { RefusalLine } from "@/shared/ui/RefusalLine";
import { useOneAnswer } from "@/shared/ui/useOneAnswer";
import { Button } from "@/shared/ui/primitives/button";
import { SendButton } from "@/shared/ui/SendButton";

/** Adding a group: a name, and nothing asked of the core while it is blank. */
export function AddGroup({
  onAdd,
  onClose,
}: {
  /** Asks for the group, and answers whether it now exists. */
  onAdd: (name: string) => Promise<boolean>;
  onClose: () => void;
}) {
  const t = useTranslation();
  const [typed, setTyped] = useState("");
  const { busy, refused, send } = useOneAnswer(onClose);
  const named = typed.trim() !== "";
  const ready = named && !busy;

  return (
    <Panel
      title={t("group.addTitle")}
      busy={busy}
      onCancel={onClose}
      onSubmit={() => {
        if (ready) send(() => onAdd(typed));
      }}
    >
      <NameField
        label={t("group.addName")}
        value={typed}
        onChange={setTyped}
        placeholder={t("group.addPlaceholder")}
        longest={LONGEST_GROUP_NAME}
      />
      {refused && <RefusalLine>{t("group.addNotSaved")}</RefusalLine>}
      <div className="flex gap-2">
        <SendButton ready={named} waiting={busy}>
          {t("group.add")}
        </SendButton>
        <Button type="button" variant="ghost" disabled={busy} onClick={onClose}>
          {t("group.addCancel")}
        </Button>
      </div>
    </Panel>
  );
}
