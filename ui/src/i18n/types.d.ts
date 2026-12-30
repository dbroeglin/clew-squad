import type en from "./messages/en.json";
import type { Locale } from "./locale";

// Message IDs are type-checked against the English source catalogue.
declare global {
  namespace FormatjsIntl {
    interface Message {
      ids: keyof typeof en;
    }
    interface IntlConfig {
      locale: Locale;
    }
  }
}
