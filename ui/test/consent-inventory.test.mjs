import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { readInventory } from "../src/consent/inventory.ts";

test("every inventory field has consent copy in both locales, with no stale field copy", () => {
  const markdown = readFileSync(new URL("../../docs/privacy/ai-data-inventory.md", import.meta.url), "utf8");
  const { version, fields } = readInventory(markdown);
  assert.ok(version >= 3);
  const messages = fields.map(field => field.message);
  assert.ok(messages.includes("consent.field.capture_correction"));
  for (const locale of ["en", "fr"]) {
    const catalogue = JSON.parse(readFileSync(new URL(`../src/i18n/messages/${locale}.json`, import.meta.url)));
    assert.deepEqual(Object.keys(catalogue).filter(key => key.startsWith("consent.field.")).sort(), [...messages].sort(),
      `consent inventory fields in ${locale}`);
  }
});

test("the disclosure reflects a feature's change from optional data to required", () => {
  const markdown = readFileSync(new URL("../../docs/privacy/ai-data-inventory.md", import.meta.url), "utf8");
  const hint = text => readInventory(text).fields.find(field => field.message === "consent.field.learner_message")
    ?.features.find(feature => feature.message === "consent.feature.hint");
  assert.deepEqual(hint(markdown), { message: "consent.feature.hint", optional: true });
  assert.deepEqual(hint(markdown.replace("| optional |", "| ✅ |")),
    { message: "consent.feature.hint", optional: false });
});
