import { Check } from "lucide-react";
import { useId } from "react";

import { useI18n, type TranslationKey } from "@/shared/i18n";

/**
 * One palette as it is offered: shown by three of its own colours — its ground, its accent and its
 * text — rather than by its name alone.
 *
 * The swatches are written here as well as in the stylesheet on purpose: a person choosing colours
 * is choosing what they can see, and a preview that had to wait for the theme to change would make
 * them try each one to find out. The names are the ones these schemes are known by elsewhere.
 */
export type Palette<T extends string> = {
  value: T;
  key: TranslationKey;
  swatch: [string, string, string];
};

/**
 * The palettes of the side the window wears.
 *
 * One element for both sides, whichever palettes it holds: turning from light to dark changes its
 * heading and its palettes and leaves it where it stands. Both sides fill the same number of rows,
 * two to a row or three, so its height does not change either. A scheme chosen is then a scheme
 * seen, and the theme is left as it was: following the system stays following it.
 */
export function Palettes<T extends string>({
  label,
  hint,
  schemes,
  chosen,
  disabled = false,
  onChoose,
}: {
  label: string;
  hint: string;
  schemes: ReadonlyArray<Palette<T>>;
  chosen: T;
  disabled?: boolean;
  onChoose: (value: T) => void;
}) {
  const { t } = useI18n();
  const heading = useId();

  return (
    <div role="group" aria-labelledby={heading}>
      <p id={heading} className="text-sm font-medium">
        {label}
      </p>
      <p className="text-xs text-muted-foreground">{hint}</p>

      <div className="mt-3 grid grid-cols-2 gap-2 sm:grid-cols-3">
        {schemes.map((scheme) => (
          <button
            key={scheme.value}
            type="button"
            aria-pressed={chosen === scheme.value}
            disabled={disabled}
            onClick={() => onChoose(scheme.value)}
            className={`flex items-center gap-3 rounded-md border p-2 text-start text-sm transition-colors ${
              chosen === scheme.value
                ? "border-ring bg-muted"
                : "border-border hover:bg-muted/60"
            }`}
          >
            <span
              aria-hidden="true"
              className="flex size-8 shrink-0 overflow-hidden rounded-md border border-border/60"
            >
              {scheme.swatch.map((colour) => (
                <span
                  key={colour}
                  className="flex-1"
                  style={{ backgroundColor: colour }}
                />
              ))}
            </span>
            <span className="min-w-0 flex-1 truncate">{t(scheme.key)}</span>
            {chosen === scheme.value && (
              <Check
                aria-hidden="true"
                className="size-4 shrink-0 text-muted-foreground"
              />
            )}
          </button>
        ))}
      </div>
    </div>
  );
}
