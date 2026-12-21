import { useI18n } from "@/shared/i18n";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/shared/ui/primitives/tooltip";

/**
 * An address in the header of a message, which opens a new message to it when pressed. It reads as
 * the text around it and is underlined under the pointer, its name and its tooltip say what
 * pressing does, and its text can still be selected and copied with the line it stands in. Set
 * apart from the words around it, as every address in the header is, so that a list joined right
 * to left cannot reorder it.
 *
 * Beside a name it stands in the angle brackets mail writes it in, drawn inside it: a line may
 * break on either side of a button, and brackets outside it would part from the address.
 */
export function AddressLink({
  address,
  bracketed = false,
  onWrite,
}: {
  address: string;
  bracketed?: boolean;
  onWrite: (address: string) => void;
}) {
  const { t } = useI18n();
  const said = t("reading.writeTo", { address });

  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button
          type="button"
          aria-label={said}
          className="max-w-full rounded-sm text-start align-baseline whitespace-normal select-text [overflow-wrap:anywhere] underline-offset-4 outline-none hover:underline focus-visible:underline focus-visible:ring-3 focus-visible:ring-ring/50"
          onClick={() => onWrite(address)}
        >
          {bracketed && "<"}
          <bdi>{address}</bdi>
          {bracketed && ">"}
        </button>
      </TooltipTrigger>
      {/* As wide as the words, up to a width that wraps an address as long as an address can be
          and keeps it inside the window, clear of its edge. */}
      <TooltipContent
        collisionPadding={8}
        className="max-w-80 [overflow-wrap:anywhere]"
      >
        {said}
      </TooltipContent>
    </Tooltip>
  );
}
