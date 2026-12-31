import "./styles.css";
import { createRoot } from "react-dom/client";
import { useEffect } from "react";
import { useIntl } from "react-intl";
import { I18nProvider } from "./i18n/I18nProvider";
import { AppShell } from "./layout/AppShell";
import { loadCore } from "./api/bootstrap";

const container = document.getElementById("root");
if (!container) throw new Error("Missing root element");
const root = createRoot(container);

function App(core: Awaited<ReturnType<typeof loadCore>>) {
  const intl = useIntl();
  const title = intl.formatMessage(
    { id: "app.windowTitle" },
    { appName: intl.formatMessage({ id: "app.title" }) },
  );
  useEffect(() => {
    document.title = title;
  }, [title]);

  return <AppShell {...core} simulateAi={__CLEW_SIMULATED_AI__} />;
}

async function start() {
  const core = await loadCore(location.search);
  root.render(
    <I18nProvider>
      <App {...core} />
    </I18nProvider>,
  );
}

void start();
