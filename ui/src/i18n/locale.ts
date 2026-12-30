export const SUPPORTED_LOCALES = ["en", "fr"] as const;
export type Locale = (typeof SUPPORTED_LOCALES)[number];
export const SOURCE_LOCALE: Locale = "en";

const OVERRIDE_KEY = "clew.locale";

export function isLocale(value: unknown): value is Locale {
  return SUPPORTED_LOCALES.includes(value as Locale);
}

/** Picks the first supported language from BCP 47 tags (e.g. "fr-CA" → "fr"). */
export function matchLocale(tags: readonly string[]): Locale {
  for (const tag of tags) {
    const language = tag.toLowerCase().split(/[-_]/)[0];
    if (isLocale(language)) return language;
  }
  return SOURCE_LOCALE;
}

export function detectOsLocale(): Locale {
  if (typeof navigator === "undefined") return SOURCE_LOCALE;
  return matchLocale(navigator.languages?.length ? navigator.languages : [navigator.language]);
}

export function readOverride(storage: Pick<Storage, "getItem"> | undefined = safeStorage()): Locale | null {
  try {
    const value = storage?.getItem(OVERRIDE_KEY);
    return isLocale(value) ? value : null;
  } catch {
    return null;
  }
}

// The in-memory value is authoritative; storage only persists it across reloads.
let currentOverride: Locale | null | undefined;

export function getOverride(): Locale | null {
  if (currentOverride === undefined) currentOverride = readOverride();
  return currentOverride;
}

type Listener = () => void;
const listeners = new Set<Listener>();

/** null clears the override so the UI follows the OS locale again. */
export function setOverride(locale: Locale | null): void {
  currentOverride = locale;
  try {
    const storage = safeStorage();
    if (locale === null) storage?.removeItem(OVERRIDE_KEY);
    else storage?.setItem(OVERRIDE_KEY, locale);
  } catch {
    // Persistence is best-effort (e.g. storage blocked or quota exceeded).
  }
  notify();
}

export function subscribe(listener: Listener): () => void {
  listeners.add(listener);
  if (listeners.size === 1 && typeof window !== "undefined") {
    window.addEventListener("languagechange", notify);
  }
  return () => {
    listeners.delete(listener);
    if (listeners.size === 0 && typeof window !== "undefined") {
      window.removeEventListener("languagechange", notify);
    }
  };
}

function notify(): void {
  for (const listener of listeners) listener();
}

function safeStorage(): Storage | undefined {
  try {
    return typeof localStorage === "undefined" ? undefined : localStorage;
  } catch {
    return undefined;
  }
}
