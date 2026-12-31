import assert from "node:assert/strict";
import { test } from "node:test";
import { nextPaneIndex, PANES } from "../src/layout/panes.ts";
import { getColorMode, readColorMode, setColorMode } from "../src/theme/colorMode.ts";

test("F6 cycles forwards and Shift+F6 backwards through the panes, wrapping around", () => {
  assert.deepEqual([0, 1, 2].map((i) => nextPaneIndex(i, 3, false)), [1, 2, 0]);
  assert.deepEqual([0, 1, 2].map((i) => nextPaneIndex(i, 3, true)), [2, 0, 1]);
});

test("F6 from outside the panes enters the first pane, Shift+F6 the last", () => {
  assert.equal(nextPaneIndex(-1, 3, false), 0);
  assert.equal(nextPaneIndex(-1, 3, true), 2);
  assert.equal(nextPaneIndex(-1, 0, false), -1);
});

test("the layout config has unique panes and exactly one main landmark", () => {
  assert.equal(new Set(PANES.map((pane) => pane.id)).size, PANES.length);
  assert.equal(PANES.filter((pane) => pane.landmark === "main").length, 1);
});

test("readColorMode follows the OS unless a valid override is stored", () => {
  assert.equal(readColorMode({ getItem: () => "dark" }), "dark");
  assert.equal(readColorMode({ getItem: () => "sepia" }), "auto");
  assert.equal(readColorMode({ getItem: () => null }), "auto");
  assert.equal(readColorMode({ getItem: () => { throw new Error("blocked"); } }), "auto");
});

test("setColorMode applies the override even without usable storage", () => {
  setColorMode("light");
  assert.equal(getColorMode(), "light");
  setColorMode("auto");
  assert.equal(getColorMode(), "auto");
});
