import { Text } from "@primer/react";
import { useIntl } from "react-intl";
import styles from "./views.module.css";

/** Placeholder until the tutor pane lands (#12). */
export function TutorView() {
  const intl = useIntl();
  return <Text as="p" className={styles.muted}>{intl.formatMessage({ id: "tutor.placeholder" })}</Text>;
}
