import { listOf, useI18n } from "@/shared/i18n";

/**
 * The accounts whose mail could not be read, named over the list rather than left out: a list
 * quietly short of an account is a list a person trusts and should not. Nothing while every account
 * answers.
 */
export function NotAnswering({ accounts }: { accounts: readonly string[] }) {
  const { t, language } = useI18n();
  if (accounts.length === 0) return null;

  return (
    <p
      role="status"
      className="border-b px-3 py-2 text-xs leading-snug text-muted-foreground"
    >
      {t("list.accountNotAnswering", {
        accounts: listOf(language, accounts),
      })}
    </p>
  );
}
