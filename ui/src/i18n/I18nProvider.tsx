import { useEffect, useSyncExternalStore, type ReactNode } from "react";
import { IntlProvider } from "react-intl";
import { detectOsLocale, readOverride, SOURCE_LOCALE, subscribe, type Locale } from "./locale";
import en from "./messages/en.json";
import fr from "./messages/fr.json";

const catalogues: Record<Locale, Record<string, string>> = { en, fr };

export function useLocaleState(): { locale: Locale; osLocale: Locale; override: Locale | null } {
  const osLocale = useSyncExternalStore(subscribe, detectOsLocale, () => SOURCE_LOCALE);
  const override = useSyncExternalStore(subscribe, () => readOverride(), () => null);
  return { locale: override ?? osLocale, osLocale, override };
}

export function I18nProvider({ children }: { children: ReactNode }) {
  const { locale } = useLocaleState();

  useEffect(() => {
    document.documentElement.lang = locale;
  }, [locale]);

  return (
    <IntlProvider locale={locale} defaultLocale={SOURCE_LOCALE} messages={catalogues[locale]}>
      {children}
    </IntlProvider>
  );
}
