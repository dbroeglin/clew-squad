import { FormControl, Select } from "@primer/react";
import { useIntl } from "react-intl";
import styles from "./layout/AppShell.module.css";
import { useLocaleState } from "./i18n/I18nProvider";
import { isLocale, setOverride, SUPPORTED_LOCALES } from "./i18n/locale";

const SYSTEM = "system";

export function LanguageSelect() {
  const intl = useIntl();
  const { osLocale, override } = useLocaleState();

  return (
    <FormControl className={styles.setting}>
      <FormControl.Label>{intl.formatMessage({ id: "settings.language.label" })}</FormControl.Label>
      <Select
        size="small"
        value={override ?? SYSTEM}
        onChange={(event) => setOverride(isLocale(event.target.value) ? event.target.value : null)}
      >
        <Select.Option value={SYSTEM}>
          {intl.formatMessage(
            { id: "settings.language.system" },
            { language: intl.formatMessage({ id: `settings.language.${osLocale}` }) },
          )}
        </Select.Option>
        {SUPPORTED_LOCALES.map((locale) => (
          <Select.Option key={locale} value={locale} lang={locale}>
            {intl.formatMessage({ id: `settings.language.${locale}` })}
          </Select.Option>
        ))}
      </Select>
    </FormControl>
  );
}
