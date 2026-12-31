// The Tauri adapter (#31): its truncation and cancellation handling over a
// mocked IPC, then the shared CoreApi contract suite in a real webview against
// the desktop shell's commands, capabilities and CSP (contract_desktop).
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { after, before, describe, test } from "node:test";
import { fileURLToPath } from "node:url";
import { build } from "vite";
import { createTauriCoreApi } from "../src/api/tauri/tauri-core-api.ts";
import { clearMocks, mockIPC } from "../src/api/tauri/test-support.ts";
import { coreApiContract } from "./core-api-contract.ts";

const repoRoot = fileURLToPath(new URL("../..", import.meta.url));
const request = { exerciseId: "p:e", mode: "ai", replyLanguage: null };
const chunk = { kind: "chunk", markdown: "Commencez par ", level: "l1", provenance: "ai" };
const transportFailed = { kind: "error", error: { code: "transportFailed" } };

// The Tauri JS API expects a browser window.
globalThis.window ??= globalThis;

/** Mocks the shell: `nextHint(channel, args)` scripts each `next_hint` call. */
function mockShell(nextHint, other = () => undefined) {
  const calls = [];
  mockIPC((command, args) => {
    calls.push({ command, args });
    if (command !== "next_hint") return other(command, args);
    let index = 0;
    const send = (message) => globalThis.window.__TAURI_INTERNALS__.runCallback(args.onEvent.id, { index: index++, message });
    return nextHint(send, args);
  });
  return calls;
}

async function collect(events) {
  const received = [];
  for await (const event of events) received.push(event);
  return received;
}

describe("Tauri adapter over mocked IPC", () => {
  after(() => clearMocks());

  test("keeps received chunks and reports transportFailed when the stream is truncated", async () => {
    // The shell reports two sent events but only the chunk arrives.
    mockShell(async (send) => {
      send(chunk);
      return 1;
    });
    assert.deepEqual(await collect(createTauriCoreApi().nextHint(request)), [chunk, transportFailed]);
  });

  test("keeps received chunks and reports transportFailed when the command fails", async () => {
    mockShell(async (send) => {
      send(chunk);
      throw "IPC failure";
    });
    assert.deepEqual(await collect(createTauriCoreApi().nextHint(request)), [chunk, transportFailed]);
  });

  test("waits for events that arrive after the command resolves", async () => {
    mockShell(async (send) => {
      setTimeout(() => {
        send(chunk);
        send({ kind: "end" });
      }, 10);
      return 2;
    });
    assert.deepEqual(await collect(createTauriCoreApi().nextHint(request)), [chunk, { kind: "end" }]);
  });

  test("rejects a malformed event as transportFailed", async () => {
    for (const malformed of [{ markdown: "" }, { level: "l99" }, { provenance: "unknown" }]) {
      mockShell(async (send) => {
        send({ ...chunk, ...malformed });
        return new Promise(() => {});
      });
      assert.deepEqual(await collect(createTauriCoreApi().nextHint(request)), [transportFailed], JSON.stringify(malformed));
    }
  });

  test("abort yields cancelled and cancels the stream on its channel", async () => {
    const controller = new AbortController();
    const calls = mockShell(async (send) => {
      send(chunk);
      return new Promise(() => {});
    });
    const received = [];
    for await (const event of createTauriCoreApi().nextHint(request, controller.signal)) {
      received.push(event);
      if (event.kind === "chunk") controller.abort();
    }
    assert.deepEqual(received, [chunk, { kind: "cancelled" }]);
    const [start, cancel] = calls;
    assert.equal(cancel.command, "cancel_hint");
    assert.equal(cancel.args.stream, start.args.onEvent.id);
  });

  test("abort cancels the stream even if the consumer stops reading", async () => {
    const controller = new AbortController();
    const calls = mockShell(async (send) => {
      send(chunk);
      return new Promise(() => {});
    });
    const events = createTauriCoreApi().nextHint(request, controller.signal)[Symbol.asyncIterator]();
    assert.deepEqual(await events.next(), { value: chunk, done: false });
    controller.abort();
    await new Promise((resolve) => setTimeout(resolve, 0));
    assert.deepEqual(calls.map(({ command }) => command), ["next_hint", "cancel_hint"]);
  });

  test("closing the iterator during a stalled read settles it and cancels once", async () => {
    const calls = mockShell(async (send) => {
      send(chunk);
      return new Promise(() => {});
    });
    const events = createTauriCoreApi().nextHint(request)[Symbol.asyncIterator]();
    assert.deepEqual(await events.next(), { value: chunk, done: false });
    const pending = events.next();
    const closed = events.return();
    const timeout = new Promise((_, reject) => setTimeout(() => reject(new Error("read did not settle")), 1000));
    assert.deepEqual(await Promise.race([pending, timeout]), { value: { kind: "cancelled" }, done: false });
    assert.deepEqual(await Promise.race([closed, timeout]), { value: undefined, done: true });
    assert.deepEqual(calls.map(({ command }) => command), ["next_hint", "cancel_hint"]);
  });

  test("does not cancel a stream that finished", async () => {
    const calls = mockShell(async (send) => {
      send(chunk);
      send({ kind: "end" });
      return 2;
    });
    await collect(createTauriCoreApi().nextHint(request));
    assert.deepEqual(calls.map(({ command }) => command), ["next_hint"]);
  });

  test("unary calls reject with the command's ApiError, or transportFailed", async () => {
    mockShell(() => {}, (command) => {
      if (command === "get_exercise") throw { code: "notFound", detail: "dropped" };
      throw "Command list_packs not allowed by ACL";
    });
    const api = createTauriCoreApi();
    await assert.rejects(api.getExercise("p:missing"), (error) => {
      assert.deepEqual(error, { code: "notFound" });
      return true;
    });
    await assert.rejects(api.listPacks(), (error) => {
      assert.deepEqual(error, { code: "transportFailed" });
      return true;
    });
  });
});

describe("Tauri adapter: shared CoreApi contract in the desktop shell", () => {
  const caseNames = Object.keys(coreApiContract(() => {
    throw new Error("names only");
  }));
  let results;

  before(async () => {
    await build({
      configFile: false,
      root: fileURLToPath(new URL("tauri", import.meta.url)),
      build: { outDir: fileURLToPath(new URL("../dist-contract", import.meta.url)), emptyOutDir: true },
      logLevel: "warn",
    });
    const cargo = spawnSync(
      "cargo",
      [
        "build", "--locked", "-p", "clew-desktop", "--features", "contract-tests",
        "--example", "contract_desktop", "--message-format=json-render-diagnostics",
      ],
      { cwd: repoRoot, encoding: "utf8", stdio: ["ignore", "pipe", "inherit"], maxBuffer: 64 * 1024 * 1024 },
    );
    assert.equal(cargo.status, 0, "cargo build of the contract desktop app failed");
    const executable = cargo.stdout.split("\n")
      .filter((line) => line.startsWith("{"))
      .map((line) => JSON.parse(line))
      .find((message) => message.reason === "compiler-artifact" && message.target?.name === "contract_desktop")
      ?.executable;
    assert.ok(executable, "contract desktop executable not found in cargo output");

    const app = spawn(executable, [], { cwd: repoRoot, stdio: ["ignore", "pipe", "inherit"] });
    let stdout = "";
    app.stdout.on("data", (data) => (stdout += data));
    const timer = setTimeout(() => app.kill(), 120_000);
    const code = await new Promise((resolve) => app.once("exit", resolve));
    clearTimeout(timer);
    assert.equal(code, 0, `the contract desktop app exited with ${code}`);
    const report = stdout.split("\n").filter((line) => line.startsWith("[")).at(-1);
    assert.ok(report, `no contract report on stdout: ${stdout}`);
    results = new Map(JSON.parse(report).map((result) => [result.name, result]));
  // A cold build of the desktop shell can take over ten minutes.
  }, { timeout: 1_200_000 });

  for (const name of [
    ...caseNames,
    "ipc: the webview has no global event permissions",
    "ipc: commands outside the app ACL are denied",
    "ipc: the CSP allows Tauri IPC without violations",
  ]) {
    test(name, () => {
      const result = results.get(name);
      assert.ok(result, "case did not run in the webview");
      assert.ok(result.ok, result.error);
    });
  }
});
