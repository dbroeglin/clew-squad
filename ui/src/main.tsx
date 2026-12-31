import { createRoot } from "react-dom/client";
import { useEffect } from "react";
import { FormattedMessage, useIntl } from "react-intl";
import { I18nProvider } from "./i18n/I18nProvider";
import { LanguageSelect } from "./LanguageSelect";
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

  return (
    <>
      <h1>
        <FormattedMessage id="app.title" />
      </h1>
      <LanguageSelect />
      {mockPacks !== undefined && (
        <section>
          <h2><FormattedMessage id="mock.title" /></h2>
          {mockPacks === null ? (
            <p role="alert"><FormattedMessage id="mock.loadError" /></p>
          ) : mockPacks.map(pack => (
            <div key={pack.id} lang={pack.language}>
              <h3>{pack.title}</h3>
              <ul>
                {pack.exercises.map(exercise => <li key={exercise.id}>{exercise.title}</li>)}
              </ul>
            </div>
          ))}
        </section>
      )}
    </>
  );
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
