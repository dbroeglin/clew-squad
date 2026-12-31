import "./styles.css";
import { createRoot } from "react-dom/client";
import { useEffect } from "react";
import { useIntl } from "react-intl";
import { I18nProvider } from "./i18n/I18nProvider";
import { AppShell } from "./layout/AppShell";
import { consentInventory, createSampleCoreApi } from "./api/mock/sample";
import type { CoreApi } from "./api/core-api";
import type { PackSummary } from "./api/dto.generated";

const container = document.getElementById("root");
if (!container) throw new Error("Missing root element");
const root = createRoot(container);

function App({ mockApi, mockPacks }: { mockApi?: CoreApi; mockPacks?: PackSummary[] | null }) {
  const intl = useIntl();
  const title = intl.formatMessage(
    { id: "app.windowTitle" },
    { appName: intl.formatMessage({ id: "app.title" }) },
  );
  useEffect(() => {
    document.title = title;
  }, [title]);

  return <AppShell courses={mockPacks} mock={mockApi && { api: mockApi, inventory: consentInventory }} />;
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
  const mockApi = import.meta.env.MODE === "mock" || import.meta.env.VITE_CLEW_MOCK === "true"
    ? createSampleCoreApi()
    : undefined;
  const mockPacks = mockApi && await loadMockPacks(mockApi);
  root.render(
    <I18nProvider>
      <App mockApi={mockApi} mockPacks={mockPacks} />
    </I18nProvider>,
  );
}

void start();
