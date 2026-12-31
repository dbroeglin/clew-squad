import { FormControl, Select } from "@primer/react";
import { useIntl } from "react-intl";
import styles from "../layout/AppShell.module.css";
import { COLOR_MODES, isColorMode, setColorMode, useColorMode } from "./colorMode";

export function ThemeSelect() {
  const intl = useIntl();
  const mode = useColorMode();

  return (
    <FormControl className={styles.setting}>
      <FormControl.Label>{intl.formatMessage({ id: "settings.theme.label" })}</FormControl.Label>
      <Select
        size="small"
        value={mode}
        onChange={(event) => {
          if (isColorMode(event.target.value)) setColorMode(event.target.value);
        }}
      >
        {COLOR_MODES.map((option) => (
          <Select.Option key={option} value={option}>
            {intl.formatMessage({ id: `settings.theme.${option}` })}
          </Select.Option>
        ))}
      </Select>
    </FormControl>
  );
}
