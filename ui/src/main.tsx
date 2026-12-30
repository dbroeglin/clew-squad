import { createRoot } from "react-dom/client";
import { useEffect } from "react";
import { FormattedMessage, useIntl } from "react-intl";
import { I18nProvider } from "./i18n/I18nProvider";
import { LanguageSelect } from "./LanguageSelect";

const root = document.getElementById("root");
if (!root) throw new Error("Missing root element");

function App() {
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
    </>
  );
}

createRoot(root).render(
  <I18nProvider>
    <App />
  </I18nProvider>,
);
