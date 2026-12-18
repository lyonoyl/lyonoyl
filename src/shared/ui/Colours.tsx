import { useI18n, type TranslationKey } from "@/shared/i18n";
import type { DarkSchemeDto } from "@/shared/ipc/generated/DarkSchemeDto";
import type { LightSchemeDto } from "@/shared/ipc/generated/LightSchemeDto";
import type { PreferencesDto } from "@/shared/ipc/generated/PreferencesDto";
import type { ThemeDto } from "@/shared/ipc/generated/ThemeDto";
import { Choice } from "@/shared/ui/Choice";
import { isDark, useSystemIsDark } from "@/shared/ui/darkness";
import { Palettes, type Palette } from "@/shared/ui/Palettes";

/**
 * The words shown with the colours, each a key of the screen that offers them. A screen's words are
 * its own, even where they read the same as another's: changing them in one place leaves the other
 * as it was.
 */
export type ColoursWords = {
  theme: TranslationKey;
  themeHint: TranslationKey;
  themes: Readonly<Record<ThemeDto, TranslationKey>>;
  darkColours: TranslationKey;
  darkColoursHint: TranslationKey;
  lightColours: TranslationKey;
  lightColoursHint: TranslationKey;
  schemes: Readonly<Record<DarkSchemeDto | LightSchemeDto, TranslationKey>>;
};

/** Light, dark, or as the system has it, in the order they are offered. */
const THEMES: ReadonlyArray<ThemeDto> = ["system", "light", "dark"];

/** A palette as this control holds it: its colours, with its name left to the screen. */
type Unnamed<T extends string> = Omit<Palette<T>, "key">;

/** The dark palettes. */
const DARK_SCHEMES: ReadonlyArray<Unnamed<DarkSchemeDto>> = [
  { value: "graphite", swatch: ["#252525", "#3f3f3f", "#e8e8e8"] },
  { value: "dracula", swatch: ["#282a36", "#bd93f9", "#f8f8f2"] },
  { value: "nord", swatch: ["#2e3440", "#88c0d0", "#eceff4"] },
  { value: "solarizedDark", swatch: ["#002b36", "#268bd2", "#eee8d5"] },
  { value: "gruvboxDark", swatch: ["#282828", "#fabd2f", "#ebdbb2"] },
  { value: "oneDark", swatch: ["#282c34", "#61afef", "#abb2bf"] },
];

/** The light palettes. */
const LIGHT_SCHEMES: ReadonlyArray<Unnamed<LightSchemeDto>> = [
  { value: "paper", swatch: ["#ffffff", "#e5e5e5", "#171717"] },
  { value: "solarizedLight", swatch: ["#fdf6e3", "#2074af", "#073642"] },
  { value: "gruvboxLight", swatch: ["#fbf1c7", "#af3a03", "#3c3836"] },
  { value: "catppuccinLatte", swatch: ["#eff1f5", "#8839ef", "#4c4f69"] },
  { value: "rosePineDawn", swatch: ["#faf4ed", "#286983", "#464261"] },
];

/**
 * The window's colours: light, dark or the system's, and the palette of the side it wears. Offered
 * on the settings screen and on the onboarding, each of which hands it the words it shows, writes a
 * choice the moment it is made and wears what the core stored; the two controls stand one under the
 * other, as siblings in their caller's column.
 */
export function Colours({
  preferences,
  words,
  disabled = false,
  onTheme,
  onDarkScheme,
  onLightScheme,
}: {
  preferences: Pick<PreferencesDto, "theme" | "darkScheme" | "lightScheme">;
  words: ColoursWords;
  disabled?: boolean;
  onTheme: (theme: ThemeDto) => void;
  onDarkScheme: (scheme: DarkSchemeDto) => void;
  onLightScheme: (scheme: LightSchemeDto) => void;
}) {
  const { t } = useI18n();
  /**
   * Whether the window wears its dark colours now: the dark palettes are offered only then, and the
   * light ones only otherwise. A palette offered on the side not worn would move a swatch when
   * chosen and nothing else on the screen, which reads as a control that does not work.
   */
  const darkNow = isDark(preferences.theme, useSystemIsDark());
  const named = <T extends DarkSchemeDto | LightSchemeDto>(
    schemes: ReadonlyArray<Unnamed<T>>,
  ): ReadonlyArray<Palette<T>> =>
    schemes.map((scheme) => ({ ...scheme, key: words.schemes[scheme.value] }));

  return (
    <>
      <Choice
        label={t(words.theme)}
        hint={t(words.themeHint)}
        options={THEMES.map((theme) => ({
          value: theme,
          label: t(words.themes[theme]),
          chosen: preferences.theme === theme,
        }))}
        disabled={disabled}
        onChoose={(value) => onTheme(value as ThemeDto)}
      />

      {/* One block for both sides: turning from light to dark changes the palettes it offers,
          in the same place and the same height, so nothing on the screen moves. */}
      {darkNow ? (
        <Palettes
          label={t(words.darkColours)}
          hint={t(words.darkColoursHint)}
          schemes={named(DARK_SCHEMES)}
          chosen={preferences.darkScheme}
          disabled={disabled}
          onChoose={onDarkScheme}
        />
      ) : (
        <Palettes
          label={t(words.lightColours)}
          hint={t(words.lightColoursHint)}
          schemes={named(LIGHT_SCHEMES)}
          chosen={preferences.lightScheme}
          disabled={disabled}
          onChoose={onLightScheme}
        />
      )}
    </>
  );
}
