import assert from "node:assert/strict";
import { test } from "node:test";
import { ESLint } from "eslint";

test("ESLint bans literal Tauri imports and re-exports outside the Tauri adapter", async () => {
  const eslint = new ESLint();
  for (const [source, ruleId] of [
    ['import "@tauri-apps/api";', "no-restricted-imports"],
    ['export { invoke } from "@tauri-apps/api/core";', "no-restricted-imports"],
    ['export * from "@tauri-apps/api/event";', "no-restricted-imports"],
    ['void import("@tauri-apps/plugin-dialog");', "no-restricted-syntax"],
    ['void import(`@tauri-apps/${name}`);', "no-restricted-syntax"],
    ['export type App = import("@tauri-apps/api/app").App;', "no-restricted-syntax"],
    ['export import Tauri = require("@tauri-apps/api");', "no-restricted-syntax"],
    ['require("@tauri-apps/plugin-dialog");', "no-restricted-syntax"],
  ]) {
    for (const filePath of ["src/api/mock/probe.ts", "tests/tauri/probe.ts"]) {
      const [{ messages }] = await eslint.lintText(source, { filePath });
      assert.ok(messages.some(message => message.ruleId === ruleId), `${filePath}: ${source}`);
    }
  }

  const [{ messages }] = await eslint.lintText('import "@tauri-apps/api";', {
    filePath: "src/api/tauri/probe.ts",
  });
  assert.deepEqual(messages, []);
});
