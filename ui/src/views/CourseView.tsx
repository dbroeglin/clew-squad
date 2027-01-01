import { Button, Heading, Text } from "@primer/react";
import { useEffect, useState } from "react";
import { useIntl } from "react-intl";
import type { Components } from "react-markdown";
import type { CoreApi } from "../api/core-api";
import type { Exercise, ExerciseSummary, PackSummary } from "../api/dto.generated";
import { MarkdownContent } from "../markdown/MarkdownContent";
import { completeExercise, openExercise } from "./exerciseProgress";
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
  const [openSaveFailed, setOpenSaveFailed] = useState(false);
  const [completionSaveFailed, setCompletionSaveFailed] = useState(false);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    void openExercise(api, summary.id, signal).then(
      (result) => {
        if (signal.aborted || !result) return;
        setExercise(result.exercise);
        setOpenSaveFailed(false);
        void result.openSaveFailed.then((failed) => {
          if (!signal.aborted && failed) setOpenSaveFailed(true);
        });
      },
      (error: unknown) => {
        if (signal.aborted) return;
        console.error("Could not load the exercise", error);
        setExercise(null);
      },
    );
    return () => controller.abort();
  }, [api, summary.id]);

  async function markAsDone() {
    if (!exercise || exercise.completed || saving) return;
    setSaving(true);
    setCompletionSaveFailed(false);
    try {
      setExercise(await completeExercise(api, exercise));
    } catch (error) {
      console.error("Could not record exercise completion", error);
      setCompletionSaveFailed(true);
    } finally {
      setSaving(false);
    }
  }

  return (
    <article lang={exercise?.language}>
      <Heading as="h4" variant="small">{exercise?.title ?? summary.title}</Heading>
      {exercise ? (
        <>
          <div lang={intl.locale}>
            <Button size="small" aria-disabled={saving || exercise.completed} onClick={() => void markAsDone()}>
              {intl.formatMessage({ id: exercise.completed ? "exercise.completed" : "exercise.markDone" })}
            </Button>
            <span className={styles.visuallyHidden} role="status">
              {exercise.completed && intl.formatMessage({ id: "exercise.completed" })}
            </span>
            {openSaveFailed && <p role="alert">{intl.formatMessage({ id: "exercise.openSaveFailed" })}</p>}
            {completionSaveFailed && <p role="alert">{intl.formatMessage({ id: "exercise.completionSaveFailed" })}</p>}
          </div>
          <MarkdownContent markdown={exercise.markdown} headings={exerciseHeadings} />
        </>
      ) : (
        <Text as="p" role="status" lang={intl.locale} className={styles.muted}>
          {intl.formatMessage({ id: exercise === null ? "exercise.loadError" : "exercise.loading" })}
        </Text>
      )}
    </article>
  );
}

export function CourseView({ api, course, exercise, onSelect }: {
  api?: CoreApi;
  course: PackSummary | undefined;
  exercise: ExerciseSummary | undefined;
  onSelect(id: string): void;
}) {
  const intl = useIntl();

  if (!course) {
    return <Text as="p" className={styles.muted}>{intl.formatMessage({ id: "course.none" })}</Text>;
  }
  return (
    <div lang={course.language}>
      <Heading as="h3" variant="medium">{course.title}</Heading>
      <ul className={styles.list}>
        {course.exercises.map((item) => (
          <li key={item.id}>
            {api ? (
              <Button
                size="small"
                variant="invisible"
                aria-pressed={item.id === exercise?.id}
                onClick={() => onSelect(item.id)}
              >
                {item.title}
              </Button>
            ) : item.title}
          </li>
        ))}
      </ul>
      {api && exercise && <ExerciseView key={exercise.id} api={api} summary={exercise} />}
    </div>
  );
}
