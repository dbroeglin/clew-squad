import { NavList, Text } from "@primer/react";
import { useIntl } from "react-intl";
import type { PackSummary } from "../api/dto.generated";
import styles from "./views.module.css";

export interface CoursesViewProps {
  /** `undefined`: no data source yet; `null`: the courses failed to load. */
  courses: PackSummary[] | null | undefined;
  selectedId: string | undefined;
  onSelect(id: string): void;
}

export function CoursesView({ courses, selectedId, onSelect }: CoursesViewProps) {
  const intl = useIntl();

  if (courses === null) {
    return <Text as="p" role="alert">{intl.formatMessage({ id: "courses.loadError" })}</Text>;
  }
  if (!courses?.length) {
    return <Text as="p" className={styles.muted}>{intl.formatMessage({ id: "courses.empty" })}</Text>;
  }
  return (
    <NavList aria-label={intl.formatMessage({ id: "courses.listLabel" })}>
      {courses.map((course) => (
        <NavList.Item
          key={course.id}
          as="button"
          type="button"
          lang={course.language}
          aria-current={course.id === selectedId ? "true" : undefined}
          onClick={() => onSelect(course.id)}
        >
          {course.title}
        </NavList.Item>
      ))}
    </NavList>
  );
}
