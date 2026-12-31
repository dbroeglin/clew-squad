import { Heading, Text } from "@primer/react";
import { useIntl } from "react-intl";
import type { PackSummary } from "../api/dto.generated";
import styles from "./views.module.css";

export function CourseView({ course }: { course: PackSummary | undefined }) {
  const intl = useIntl();

  if (!course) {
    return <Text as="p" className={styles.muted}>{intl.formatMessage({ id: "course.none" })}</Text>;
  }
  return (
    <div lang={course.language}>
      <Heading as="h3" variant="medium">{course.title}</Heading>
      <ul className={styles.list}>
        {course.exercises.map((exercise) => <li key={exercise.id}>{exercise.title}</li>)}
      </ul>
    </div>
  );
}
