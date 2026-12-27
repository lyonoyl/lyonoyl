/**
 * Which mailbox a row's message is in, where the list holds the mail of more than one: its address
 * alone to the eye, cut short with an ellipsis where the line is too narrow for all of it, and the
 * line naming it to a screen reader.
 */
export function MailboxAddress({
  address,
  said,
  className,
}: {
  address: string;
  /** What a screen reader says in its place. */
  said: string;
  className: string;
}) {
  return (
    <span className={`min-w-0 shrink-0 ${className}`}>
      <span className="sr-only">{said}</span>
      {/* Set apart, so an address written in another script keeps its own direction in the row. */}
      <bdi aria-hidden="true" className="min-w-0 truncate">
        {address}
      </bdi>
    </span>
  );
}
