import assert from "node:assert/strict";
import { test } from "node:test";
import { formatDate, formatNumber } from "../src/i18n/format.ts";
import { getOverride, matchLocale, readOverride, setOverride } from "../src/i18n/locale.ts";

test("matchLocale picks the first supported language from OS tags", () => {
  assert.equal(matchLocale(["fr-FR", "en-US"]), "fr");
  assert.equal(matchLocale(["de-DE", "fr_CA"]), "fr");
  assert.equal(matchLocale(["EN-gb"]), "en");
});

test("matchLocale falls back to English for unsupported or empty lists", () => {
  assert.equal(matchLocale(["de-DE", "es"]), "en");
  assert.equal(matchLocale([]), "en");
});

test("readOverride ignores missing or unsupported stored values", () => {
  assert.equal(readOverride({ getItem: () => "fr" }), "fr");
  assert.equal(readOverride({ getItem: () => "de" }), null);
  assert.equal(readOverride({ getItem: () => null }), null);
  assert.equal(readOverride({ getItem: () => { throw new Error("blocked"); } }), null);
});

test("setOverride applies the override even without usable storage", () => {
  setOverride("fr");
  assert.equal(getOverride(), "fr");
  setOverride(null);
  assert.equal(getOverride(), null);
});

test("formatting helpers follow the locale", () => {
  const date = new Date(Date.UTC(2026, 11, 30, 12));
  const options = { dateStyle: "long", timeZone: "UTC" } as const;
  assert.equal(formatDate("en", date, options), "December 30, 2026");
  assert.equal(formatDate("fr", date, options), "30 décembre 2026");
  assert.equal(formatNumber("en", 1234.5), "1,234.5");
  assert.equal(formatNumber("fr", 1234.5), "1\u202f234,5");
});
