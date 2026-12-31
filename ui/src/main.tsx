import "./styles.css";
import { createRoot } from "react-dom/client";
import { useEffect } from "react";
import { useIntl } from "react-intl";
import { I18nProvider } from "./i18n/I18nProvider";
import { AppShell } from "./layout/AppShell";
import type { ConsentSettingsProps } from "./consent/ConsentSettings";
import type { CoreApi } from "./api/core-api";
import type { PackSummary } from "./api/dto.generated";

const container = document.getElementById("root");
if (!container) throw new Error("Missing root element");
const root = createRoot(container);

function App({ mock, mockPacks }: { mock?: ConsentSettingsProps; mockPacks?: PackSummary[] | null }) {
  const intl = useIntl();
  const title = intl.formatMessage(
    { id: "app.windowTitle" },
    { appName: intl.formatMessage({ id: "app.title" }) },
  );
  useEffect(() => {
    document.title = title;
  }, [title]);

  return <AppShell api={mock?.api} courses={mockPacks} mock={mock} simulateAi={__CLEW_SIMULATED_AI__} />;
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
  const sample = __CLEW_USE_MOCK__ ? await import("./api/mock/sample") : undefined;
  const scenario = __CLEW_SIMULATED_AI__ && sample
    ? sample.readSampleScenario(new URLSearchParams(location.search).get("tutor")) ?? "reply"
    : null;
  const mock = sample && { api: sample.createSampleCoreApi(scenario), inventory: sample.consentInventory };
  const mockPacks = mock && await loadMockPacks(mock.api);
  root.render(
    <I18nProvider>
      <App mock={mock} mockPacks={mockPacks} />
    </I18nProvider>,
  );
}

void start();
