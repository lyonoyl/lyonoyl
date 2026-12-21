import { writerOf } from "@/entities/message";
import { useI18n } from "@/shared/i18n";
import { AddressLink } from "./AddressLink";
import type { MessageDetailsDto } from "@/shared/ipc/generated/MessageDetailsDto";

/**
 * Who a message is from: the name it gave, then the address it came from, dimmed, in the angle
 * brackets mail writes it in, so the line copies as an address a message can be sent to. The name
 * is whatever the sender typed, so any name can stand over any address: the address is what says
 * where the message came from. A message that gave one of the two shows that one. Where the window
 * can open a new message, the address is pressed to write to it.
 *
 * The name and the address are each set apart from the words around them, so that a name written
 * right to left, or one carrying a character that turns text around, cannot reorder the address.
 */
export function Sender({
  message,
  onWrite,
}: {
  message: Pick<MessageDetailsDto, "sender" | "senderAddress">;
  onWrite?: (address: string) => void;
}) {
  const { t } = useI18n();
  const { name, address } = writerOf(message);

  if (address === null) {
    return name === null ? t("reading.unknownSender") : <bdi>{name}</bdi>;
  }
  const bracketed = name !== null;
  const shown = onWrite ? (
    <AddressLink address={address} bracketed={bracketed} onWrite={onWrite} />
  ) : (
    <bdi>{bracketed ? `<${address}>` : address}</bdi>
  );
  if (name === null) return shown;
  return (
    <>
      <bdi>{name}</bdi> <span className="text-muted-foreground">{shown}</span>
    </>
  );
}
