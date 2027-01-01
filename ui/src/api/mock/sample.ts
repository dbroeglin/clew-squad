import { createMockCoreApi, mockConsentStorageKey } from "./core-api";
import type { ApiError } from "../dto.generated";
import { consentInventory } from "../../consent/currentInventory";
import sample from "../../../../packs/sample-pt/chapters/01-reduction/iterations.md?raw";

const packId = "fr.prepa.pt.sample";
const [, title, markdown] = /^---\r?\n[\s\S]*?\r?\n---\r?\n# ([^\r\n]+)\r?\n([\s\S]*)$/.exec(sample) ?? [];
if (!title || !markdown) throw new Error("Missing title or body in the sample exercise");

export function subscribeToConsent(api: ReturnType<typeof createSampleCoreApi>, refresh: () => void) {
  function onStorage(event: StorageEvent) {
    if (event.key !== mockConsentStorageKey && event.key !== null) return;
    if (event.storageArea !== window.localStorage) return;
    api.observeConsentStorageChange(event.newValue);
    refresh();
  }
  window.addEventListener("storage", onStorage);
  return () => window.removeEventListener("storage", onStorage);
}

export function readSampleScenario(value: string | null) {
  switch (value) {
    case "reply":
    case "quota":
    case "network-loss":
    case "not-signed-in":
    case "no-consent":
    case "pack-load-failed":
      return value;
    default:
      return null;
  }
}

function pause(signal: AbortSignal) {
  return new Promise<void>((resolve) => {
    if (signal.aborted) {
      resolve();
      return;
    }
    const timer = setTimeout(finish, 450);
    function finish() {
      clearTimeout(timer);
      signal.removeEventListener("abort", finish);
      resolve();
    }
    signal.addEventListener("abort", finish, { once: true });
  });
}

export function createSampleCoreApi(scenario: ReturnType<typeof readSampleScenario> = null) {
  let loseNetwork = scenario === "network-loss";
  const api = createMockCoreApi({
    pack: { id: packId, title: "Exemples de mathématiques en PT", language: "fr" },
    exercises: [{
      id: `${packId}:ex-iterations`,
      title,
      markdown: markdown.trim(),
      hints: [
        { level: "l1", markdown: "Quel théorème du cours s'applique à $A$, vu sa symétrie ?" },
        { level: "l2", markdown: "Cherchez une base orthogonale de vecteurs propres, puis décomposez $X_0$ dans cette base : comment $A$ agit-elle sur chaque composante ?" },
        { level: "l3", markdown: String.raw`Chaque ligne de $A$ a la même somme : calculez $A(1,1,1)^{\mathsf{T}}$. Testez ensuite $(1,-1,0)^{\mathsf{T}}$, puis cherchez un vecteur orthogonal aux deux premiers.` },
      ],
    }],
    inventoryVersion: consentInventory.version,
    consentStorage: typeof window === "undefined" ? undefined : {
      getItem: key => localStorage.getItem(key),
      setItem: (key, value) => localStorage.setItem(key, value),
      removeItem: key => localStorage.removeItem(key),
    },
    async *produceAiHint(_exerciseId, language, signal) {
      if (scenario === "quota" || scenario === "not-signed-in") {
        yield { kind: "error", error: { code: scenario === "quota" ? "quotaOrEntitlement" : "notSignedIn" } };
        return;
      }
      const french = language.toLowerCase().split("-")[0] === "fr";
      yield { kind: "chunk", markdown: french ? "Placez-vous dans la base propre." : "Work in the eigenbasis." };
      await pause(signal);
      if (signal.aborted) return;
      yield { kind: "chunk", markdown: french
        ? "\n\nQue devient une composante quand sa valeur propre est élevée à la puissance $n"
        : "\n\nWhat happens to a component when its eigenvalue is raised to the power $n" };
      await pause(signal);
      if (signal.aborted) return;
      if (loseNetwork) {
        loseNetwork = false;
        yield { kind: "error", error: { code: "networkUnavailable" } };
        return;
      }
      yield { kind: "chunk", markdown: french ? "$ ?" : "$?" };
      yield { kind: "end" };
    },
  });
  if (scenario === "pack-load-failed") {
    return {
      ...api,
      async listPacks() { throw { code: "packLoadFailed" } satisfies ApiError; },
    };
  }
  return api;
}
