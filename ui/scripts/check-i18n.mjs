#!/usr/bin/env node
// Fails when a message key exists in one locale catalogue but not another,
// or when a message is empty. Usage: node scripts/check-i18n.mjs [catalogue-dir]
import { readdirSync, readFileSync, realpathSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const DEFAULT_DIR = fileURLToPath(new URL("../src/i18n/messages/", import.meta.url));

export function loadCatalogues(dir) {
  const catalogues = {};
  for (const file of readdirSync(dir).filter((name) => name.endsWith(".json")).sort()) {
    catalogues[basename(file, ".json")] = JSON.parse(readFileSync(join(dir, file), "utf8"));
  }
  return catalogues;
}

/** Returns human-readable problems; an empty array means the catalogues are consistent. */
export function checkCatalogues(catalogues) {
  const locales = Object.keys(catalogues);
  if (locales.length === 0) return ["No catalogues found."];

  const allKeys = new Set(locales.flatMap((locale) => Object.keys(catalogues[locale])));
  const problems = [];
  for (const key of [...allKeys].sort()) {
    const missing = locales.filter((locale) => !(key in catalogues[locale]));
    if (missing.length > 0) {
      problems.push(`Key "${key}" is missing in: ${missing.join(", ")}`);
    }
    for (const locale of locales) {
      const value = catalogues[locale][key];
      if (key in catalogues[locale] && (typeof value !== "string" || value.trim() === "")) {
        problems.push(`Key "${key}" is empty or not a string in: ${locale}`);
      }
    }
  }
  return problems;
}

// Compare real paths so a symlinked invocation path still runs the check.
if (process.argv[1] && realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url))) {
  const dir = process.argv[2] ? resolve(process.argv[2]) : DEFAULT_DIR;
  const catalogues = loadCatalogues(dir);
  const problems = checkCatalogues(catalogues);
  if (problems.length > 0) {
    console.error(`i18n check failed (${dir}):\n${problems.map((p) => `  - ${p}`).join("\n")}`);
    process.exit(1);
  }
  console.log(`i18n check passed: ${Object.keys(catalogues).join(", ")} catalogues have the same keys.`);
}
