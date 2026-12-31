import { Button, Heading, Text } from "@primer/react";
import { useEffect, useState } from "react";
import { useIntl } from "react-intl";
import type { Components } from "react-markdown";
import type { CoreApi } from "../api/core-api";
import type { Exercise, ExerciseSummary, PackSummary } from "../api/dto.generated";
import { MarkdownContent } from "../markdown/MarkdownContent";
import styles from "./views.module.css";

const exerciseHeadings: Pick<Components, "h1" | "h2" | "h3" | "h4" | "h5" | "h6"> = {
  h1: ({ children }) => <h5>{children}</h5>,
  h2: ({ children, id, className, lang }) => <h5 id={id} className={className} lang={lang}>{children}</h5>,
  h3: ({ children }) => <h6>{children}</h6>,
  h4: ({ children }) => <h6>{children}</h6>,
  h5: ({ children }) => <h6>{children}</h6>,
  h6: ({ children }) => <h6>{children}</h6>,
};

function ExerciseView({ api, summary }: { api: CoreApi; summary: ExerciseSummary }) {
  const intl = useIntl();
  const [exercise, setExercise] = useState<Exercise | null>();

  useEffect(() => {
    let active = true;
    void api.getExercise(summary.id).then(
      (data) => { if (active) setExercise(data); },
      (error: unknown) => {
        if (!active) return;
        console.error("Could not load the exercise", error);
        setExercise(null);
      },
    );
    return () => { active = false; };
  }, [api, summary.id]);

  return (
    <article lang={exercise?.language}>
      <Heading as="h4" variant="small">{exercise?.title ?? summary.title}</Heading>
      {exercise ? (
        <MarkdownContent markdown={exercise.markdown} headings={exerciseHeadings} />
      ) : (
        <Text as="p" role="status" lang={intl.locale} className={styles.muted}>
          {intl.formatMessage({ id: exercise === null ? "exercise.loadError" : "exercise.loading" })}
        </Text>
      )}
    </article>
  );
}

export function CourseView({ api, course }: { api?: CoreApi; course: PackSummary | undefined }) {
  const intl = useIntl();
  const [selectedId, setSelectedId] = useState<string>();
  const selected = course?.exercises.find((exercise) => exercise.id === selectedId) ?? course?.exercises[0];

  if (!course) {
    return <Text as="p" className={styles.muted}>{intl.formatMessage({ id: "course.none" })}</Text>;
  }
  return (
    <div lang={course.language}>
      <Heading as="h3" variant="medium">{course.title}</Heading>
      <ul className={styles.list}>
        {course.exercises.map((exercise) => (
          <li key={exercise.id}>
            {api ? (
              <Button
                size="small"
                variant="invisible"
                aria-pressed={exercise.id === selected?.id}
                onClick={() => setSelectedId(exercise.id)}
              >
                {exercise.title}
              </Button>
            ) : exercise.title}
          </li>
        ))}
      </ul>
      {api && selected && <ExerciseView key={selected.id} api={api} summary={selected} />}
    </div>
  );
}
