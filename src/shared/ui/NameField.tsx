import { ClearableInput } from "@/shared/ui/ClearableInput";
import { typedDirection } from "@/shared/ui/direction";

/**
 * The field a name is typed into—a group's, a folder's—with the search box's cross once there is
 * something in it.
 *
 * `longest` is the longest name the core takes, in characters. The field counts in halves of a
 * character beyond the first plane, so what it lets through is never longer than that. A field a
 * name is typed into to confirm it has no bound: the name it must match may have been made
 * elsewhere, longer than this application would make one.
 */
export function NameField({
  label,
  value,
  onChange,
  placeholder,
  longest,
}: {
  /** What a reader hears the field called, in the words of the panel it is in. */
  label: string;
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  longest?: number;
}) {
  return (
    <ClearableInput
      dir={typedDirection(value)}
      value={value}
      onChange={(event) => onChange(event.target.value)}
      placeholder={placeholder}
      aria-label={label}
      maxLength={longest}
    />
  );
}
