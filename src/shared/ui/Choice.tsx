import { useId } from "react";

/** One setting, offered as the whole of its choices at once rather than hidden behind a menu. */
export function Choice({
  label,
  hint,
  options,
  disabled = false,
  onChoose,
}: {
  label: string;
  hint: string;
  options: ReadonlyArray<{ value: string; label: string; chosen: boolean }>;
  disabled?: boolean;
  onChoose: (value: string) => void;
}) {
  const heading = useId();

  // A group by its role rather than a fieldset, as every group of choices in this window is: WebKit
  // counts a legend's height twice in its fieldset when it is first drawn and drops it at the next
  // change inside, so the group shrinks under the eyes and everything below it moves.
  return (
    <div role="group" aria-labelledby={heading}>
      <p id={heading} className="text-sm font-medium">
        {label}
      </p>
      <p className="text-xs text-muted-foreground">{hint}</p>

      <div className="mt-3 flex flex-wrap gap-2">
        {options.map((option) => (
          <button
            key={option.value}
            type="button"
            aria-pressed={option.chosen}
            disabled={disabled}
            onClick={() => onChoose(option.value)}
            className={`rounded-md border px-3 py-1.5 text-sm transition-colors ${
              option.chosen
                ? "border-ring bg-muted font-medium"
                : "border-border text-muted-foreground hover:bg-muted/60 hover:text-foreground"
            }`}
          >
            {option.label}
          </button>
        ))}
      </div>
    </div>
  );
}
