// Runs in the contract_desktop example's webview (apps/desktop/examples):
// the shared CoreApi contract suite through the real Tauri adapter, commands,
// capabilities and CSP. Reports one JSON line through `contract_report`.
import { createTauriCoreApi } from "../../src/api/tauri/tauri-core-api.ts";
import { invoke } from "../../src/api/tauri/test-support.ts";
import { contractData, coreApiContract } from "../core-api-contract.ts";

const violations: string[] = [];
document.addEventListener("securitypolicyviolation", (event) => {
  violations.push(`${event.effectiveDirective} blocked ${event.blockedURI}`);
});

interface Result {
  name: string;
  ok: boolean;
  error?: string;
}

function show(list: string, text: string) {
  const item = document.createElement("li");
  item.textContent = text;
  document.getElementById(list)?.append(item);
}

function timeout(ms: number) {
  return new Promise<never>((_, reject) => setTimeout(() => reject(new Error(`timed out after ${ms} ms`)), ms));
}

async function check(name: string, run: () => Promise<void>): Promise<Result> {
  try {
    await Promise.race([run(), timeout(15_000)]);
    show("results", `✓ ${name}`);
    return { name, ok: true };
  } catch (error) {
    const message = error instanceof Error ? error.message : JSON.stringify(error);
    show("results", `✗ ${name}: ${message}`);
    return { name, ok: false, error: message };
  }
}

const cases = coreApiContract(async (scenario) => {
  await invoke("contract_reset", { scenario });
  return {
    api: createTauriCoreApi(),
    dispose() {},
    hintRequestsStarted: () => invoke<number>("contract_hint_requests"),
    async waitForHintCancellation() {
      if (!(await invoke<boolean>("contract_hint_stopped"))) throw new Error("the shell did not stop the hint producer");
    },
  };
});

const ipcChecks: Record<string, () => Promise<void>> = {
  "ipc: the webview has no global event permissions": async () => {
    const denied = await invoke("plugin:event|listen", { event: "hint", target: { kind: "Any" }, handler: 0 })
      .then(() => false, () => true);
    if (!denied) throw new Error("plugin:event|listen was allowed");
  },
  "ipc: commands outside the app ACL are denied": async () => {
    const denied = await invoke("plugin:app|version").then(() => false, () => true);
    if (!denied) throw new Error("plugin:app|version was allowed");
  },
};

async function demo() {
  await invoke("contract_reset", { scenario: "normal" });
  const api = createTauriCoreApi();
  for (let shown = 0; shown < contractData.authoredExercise.hints.length; shown++) {
    for await (const event of api.nextHint({ exerciseId: contractData.authoredExercise.id, mode: "authored", replyLanguage: null })) {
      show("events", JSON.stringify(event));
    }
  }
  const { inventoryVersion } = await api.consentStatus();
  await api.giveConsent({ inventoryVersion });
  for await (const event of api.nextHint({ exerciseId: contractData.aiExercise.id, mode: "ai", replyLanguage: null })) {
    show("events", JSON.stringify(event));
  }
}

const results: Result[] = [];
for (const [name, run] of Object.entries({ ...cases, ...ipcChecks })) results.push(await check(name, run));
await demo().catch((error: unknown) => show("events", `demo failed: ${String(error)}`));
results.push(await check("ipc: the CSP allows Tauri IPC without violations", async () => {
  if (violations.length > 0) throw new Error(violations.join("; "));
}));
await invoke("contract_report", { report: JSON.stringify(results) });
