import "./styles.css";
import { createRoot } from "react-dom/client";
import { useEffect } from "react";
import { useIntl } from "react-intl";
import { I18nProvider } from "./i18n/I18nProvider";
import { AppShell } from "./layout/AppShell";
import { createSampleCoreApi } from "./api/mock/sample";
import type { PackSummary } from "./api/dto.generated";

const container = document.getElementById("root");
if (!container) throw new Error("Missing root element");
const root = createRoot(container);

function App({ mockPacks }: { mockPacks?: PackSummary[] | null }) {
  const intl = useIntl();
  const title = intl.formatMessage(
    { id: "app.windowTitle" },
    { appName: intl.formatMessage({ id: "app.title" }) },
  );
  useEffect(() => {
    document.title = title;
  }, [title]);

  return <AppShell courses={mockPacks} mock={mockPacks !== undefined} />;
}

async function loadMockPacks() {
  try {
    return await createSampleCoreApi().listPacks();
  } catch (error) {
    console.error("Could not load the mock packs", error);
    return null;
  }
}

async function start() {
  const mockPacks = import.meta.env.MODE === "mock" ? await loadMockPacks() : undefined;
  root.render(
    <I18nProvider>
      <App mockPacks={mockPacks} />
    </I18nProvider>,
  );
}

void start();
