import { useTranslation } from "@/shared/i18n";
import { Button } from "@/shared/ui/primitives/button";
import { RefusalLine } from "@/shared/ui/RefusalLine";
import type { Refusal } from "./refusal";

/**
 * A folder's panel saying why its change did not happen, and, where what the account signs in with
 * is what stands in the way, the button that closes the panel and asks for it again, as the
 * sidebar's own does: the password, or a sign-in through the browser.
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
      {refusal.reconnect !== null && (
        <Button
          type="button"
          variant="outline"
          size="xs"
          className="self-start"
          onClick={onReconnect}
        >
          {t(refusal.reconnect)}
        </Button>
      )}
    </>
  );
}
