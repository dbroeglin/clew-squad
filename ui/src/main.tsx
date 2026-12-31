import "./styles.css";
import { createRoot } from "react-dom/client";
import { useEffect } from "react";
import { useIntl } from "react-intl";
import { I18nProvider } from "./i18n/I18nProvider";
import { AppShell } from "./layout/AppShell";
import type { CoreApi } from "./api/core-api";
import type { PackSummary } from "./api/dto.generated";

const container = document.getElementById("root");
if (!container) throw new Error("Missing root element");
const root = createRoot(container);

function App({ api, mockPacks, simulateAi }: { api?: CoreApi; mockPacks?: PackSummary[] | null; simulateAi: boolean }) {
  const intl = useIntl();
  const title = intl.formatMessage(
    { id: "app.windowTitle" },
    { appName: intl.formatMessage({ id: "app.title" }) },
  );
  useEffect(() => {
    document.title = title;
  }, [title]);

  return <AppShell api={api} courses={mockPacks} mock={mockPacks !== undefined} simulateAi={simulateAi} />;
}

async function loadMockPacks(api: CoreApi) {
  try {
    return await api.listPacks();
  } catch (error) {
    console.error("Could not load the mock packs", error);
    return null;
  }
}

async function start() {
  let api: CoreApi | undefined;
  let simulateAi = false;
  if (__CLEW_USE_MOCK__) {
    const { createSampleCoreApi, readSampleScenario } = await import("./api/mock/sample");
    const scenario = readSampleScenario(new URLSearchParams(location.search).get("tutor"));
    api = await createSampleCoreApi(scenario);
    simulateAi = scenario !== null;
  }
  const mockPacks = api ? await loadMockPacks(api) : undefined;
  root.render(
    <I18nProvider>
      <App api={api} mockPacks={mockPacks} simulateAi={simulateAi} />
    </I18nProvider>,
  );
}

void start();
