import { createRoot } from "react-dom/client";
import { FormattedMessage } from "react-intl";
import { I18nProvider } from "./i18n/I18nProvider";
import { LanguageSelect } from "./LanguageSelect";

const root = document.getElementById("root");
if (!root) throw new Error("Missing root element");

createRoot(root).render(
  <I18nProvider>
    <h1>
      <FormattedMessage id="app.title" />
    </h1>
    <LanguageSelect />
  </I18nProvider>,
);

const lintDemo = 1;
