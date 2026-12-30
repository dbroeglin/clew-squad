import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { checkCatalogues } from "../scripts/check-i18n.mjs";

const script = fileURLToPath(new URL("../scripts/check-i18n.mjs", import.meta.url));
const fixture = fileURLToPath(new URL("./fixtures/missing-key/", import.meta.url));

test("reports keys present in one locale only, in both directions", () => {
  const problems = checkCatalogues({
    en: { greeting: "Hello", farewell: "Goodbye" },
    fr: { greeting: "Bonjour", extra: "En trop" },
  });
  assert.deepEqual(problems, [
    'Key "extra" is missing in: en',
    'Key "farewell" is missing in: fr',
  ]);
});

test("reports empty messages", () => {
  assert.deepEqual(checkCatalogues({ en: { a: "A" }, fr: { a: " " } }), ['Key "a" is empty or not a string in: fr']);
});

test("CLI exits non-zero on a missing key", () => {
  const result = spawnSync(process.execPath, [script, fixture], { encoding: "utf8" });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /Key "farewell" is missing in: fr/);
});

test("CLI passes on the shipped catalogues", () => {
  const result = spawnSync(process.execPath, [script], { encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
});

test("CLI still checks when invoked through a symlinked path", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "check-i18n-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  symlinkSync(dirname(script), join(dir, "scripts"));
  const result = spawnSync(process.execPath, [join(dir, "scripts", "check-i18n.mjs"), fixture], { encoding: "utf8" });
  assert.equal(result.status, 1);
});
