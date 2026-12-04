import { useTranslation } from "@/shared/i18n";
import { Button } from "@/shared/ui/primitives/button";
import { RefusalLine } from "@/shared/ui/RefusalLine";
import type { Refusal } from "./refusal";

/**
 * A folder's panel saying why its change did not happen, and, where the account's password is what
 * stands in the way, the button that closes the panel and asks for it, as the sidebar's own does.
 */
export function FolderRefusal({
  refusal,
  onReconnect,
}: {
  refusal: Refusal;
  onReconnect: () => void;
}) {
  const t = useTranslation();

  return (
    <>
      <RefusalLine>{refusal.words}</RefusalLine>
      {refusal.reconnect && (
        <Button
          type="button"
          variant="outline"
          size="xs"
          className="self-start"
          onClick={onReconnect}
        >
          {t("folder.reconnect")}
        </Button>
      )}
    </>
  );
}
