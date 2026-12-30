import { useIntl } from "react-intl";
import { useLocaleState } from "./i18n/I18nProvider";
import { isLocale, setOverride, SUPPORTED_LOCALES } from "./i18n/locale";

const SYSTEM = "system";

export function LanguageSelect() {
  const intl = useIntl();
  const { osLocale, override } = useLocaleState();

  return (
    <label>
      {intl.formatMessage({ id: "settings.language.label" })}{" "}
      <select
        value={override ?? SYSTEM}
        onChange={(event) => setOverride(isLocale(event.target.value) ? event.target.value : null)}
      >
        <option value={SYSTEM}>
          {intl.formatMessage(
            { id: "settings.language.system" },
            { language: intl.formatMessage({ id: `settings.language.${osLocale}` }) },
          )}
        </option>
        {SUPPORTED_LOCALES.map((locale) => (
          <option key={locale} value={locale} lang={locale}>
            {intl.formatMessage({ id: `settings.language.${locale}` })}
          </option>
        ))}
      </select>
    </label>
  );
}
