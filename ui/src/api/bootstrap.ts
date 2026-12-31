import { createHttpCoreApi } from "./http/http-core-api";
import { createTauriCoreApi, isTauri } from "./tauri/tauri-core-api";
import type { CoreApi } from "./core-api";

export async function loadCore(search: string) {
  const sample = __CLEW_USE_MOCK__ ? await import("./mock/sample") : undefined;
  const scenario = __CLEW_SIMULATED_AI__ && sample
    ? sample.readSampleScenario(new URLSearchParams(search).get("tutor")) ?? "reply"
    : null;
  const mock = sample?.createSampleCoreApi(scenario);
  const api = mock ?? (isTauri() ? createTauriCoreApi() : createHttpCoreApi());
  const subscribeToConsent = sample && mock
    ? (refresh: () => void) => sample.subscribeToConsent(mock, refresh)
    : undefined;

  return { api, courses: await loadPacks(api), mock: mock !== undefined, subscribeToConsent };
}

async function loadPacks(api: CoreApi) {
  try {
    return await api.listPacks();
  } catch (error) {
    console.error("Could not load packs", error);
    return null;
  }
}
