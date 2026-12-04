/**
 * Whether the name typed to confirm a removal is the name shown, setting aside only the spaces
 * around it and how its letters were composed. A near miss in any letter is a different group or
 * folder as far as the press knows.
 */
export function sameName(typed: string, name: string): boolean {
  return typed.trim().normalize("NFC") === name.trim().normalize("NFC");
}
