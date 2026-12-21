import { writerOf } from "@/entities/message";
import { useI18n } from "@/shared/i18n";
import type { MessageDetailsDto } from "@/shared/ipc/generated/MessageDetailsDto";

/**
 * Who a message is from: the name it gave, then the address it came from, dimmed, in the angle
 * brackets mail writes it in, so the line copies as an address a message can be sent to. The name
 * is whatever the sender typed, so any name can stand over any address: the address is what says
 * where the message came from. A message that gave one of the two shows that one.
 *
 * The name and the address are each set apart from the words around them, so that a name written
 * right to left, or one carrying a character that turns text around, cannot reorder the address.
 */
export function Sender({
  message,
}: {
  message: Pick<MessageDetailsDto, "sender" | "senderAddress">;
}) {
  const { t } = useI18n();
  const { name, address } = writerOf(message);

  if (name !== null && address !== null) {
    return (
      <>
        <bdi>{name}</bdi>{" "}
        <bdi className="text-muted-foreground">&lt;{address}&gt;</bdi>
      </>
    );
  }
  const either = name ?? address;
  return either === null ? t("reading.unknownSender") : <bdi>{either}</bdi>;
}
