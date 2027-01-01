import { BaseStyles, Heading, Label } from "@primer/react";
import { ThemeProvider } from "@primer/react/next";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { useIntl } from "react-intl";
import type { CoreApi } from "../api/core-api";
import type { PackSummary } from "../api/dto.generated";
import { LanguageSelect } from "../LanguageSelect";
import { useColorMode } from "../theme/colorMode";
import { ThemeSelect } from "../theme/ThemeSelect";
import { CourseView } from "../views/CourseView";
import { CoursesView } from "../views/CoursesView";
import { TutorView } from "../views/TutorView";
import { ConsentSettings, type ConsentSettingsProps } from "../consent/ConsentSettings";
import styles from "./AppShell.module.css";
import { nextPaneIndex, PANES, type PaneConfig, type ViewId } from "./panes";

const VIEW_TITLES = {
  courses: "pane.courses.title",
  course: "pane.course.title",
  tutor: "pane.tutor.title",
} as const satisfies Record<ViewId, string>;

export interface AppShellProps {
  api: CoreApi;
  courses: PackSummary[] | null;
  mock: boolean;
  subscribeToConsent?: ConsentSettingsProps["subscribeToConsent"];
  simulateAi?: boolean;
}

export function AppShell({ api, courses, mock, subscribeToConsent, simulateAi = false }: AppShellProps) {
  const intl = useIntl();
  const colorMode = useColorMode();
  const [selectedId, setSelectedId] = useState<string>();
  const selected = courses?.find((course) => course.id === selectedId) ?? courses?.[0];
  const [exerciseIds, setExerciseIds] = useState<Record<string, string>>({});
  const exercise = selected?.exercises.find(({ id }) => id === exerciseIds[selected.id])
    ?? selected?.exercises[0];
  const paneRefs = useRef<(HTMLElement | null)[]>([]);
  const contentIndex = PANES.findIndex((pane) => pane.landmark === "main");

  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (event.key !== "F6" || event.altKey || event.ctrlKey || event.metaKey) return;
      if (document.activeElement?.closest("dialog[open]")) return;
      const panes = paneRefs.current;
      const current = panes.findIndex((pane) => pane?.contains(document.activeElement));
      const next = panes[nextPaneIndex(current, panes.length, event.shiftKey)];
      if (!next) return;
      event.preventDefault();
      next.focus();
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const views: Record<ViewId, ReactNode> = {
    courses: <CoursesView courses={courses} selectedId={selected?.id} onSelect={setSelectedId} />,
    course: (
      <CourseView
        api={api}
        course={selected}
        exercise={exercise}
        onSelect={(id) => {
          if (selected) setExerciseIds((ids) => ({ ...ids, [selected.id]: id }));
        }}
      />
    ),
    tutor: <TutorView api={api} exerciseId={exercise?.id} packLoadFailed={courses === null}
      language={selected?.language} simulateAi={simulateAi} />,
  };

  return (
    <ThemeProvider colorMode={colorMode} dayScheme="light" nightScheme="dark">
      <BaseStyles className={styles.shell}>
        <a
          className={styles.skipLink}
          href={`#pane-${PANES[contentIndex]?.id}`}
          onClick={(event) => {
            event.preventDefault();
            paneRefs.current[contentIndex]?.focus();
          }}
        >
          {intl.formatMessage({ id: "shell.skipToContent" })}
        </a>
        <header className={styles.header}>
          <Heading as="h1" variant="small" className={styles.title}>
            {intl.formatMessage({ id: "app.title" })}
          </Heading>
          {mock && <Label variant="attention">{intl.formatMessage({ id: "mock.badge" })}</Label>}
          <div className={styles.settings}>
            <ThemeSelect />
            <LanguageSelect />
            <ConsentSettings api={api} mock={mock} onboard={courses !== null} subscribeToConsent={subscribeToConsent} />
          </div>
        </header>
        <div className={styles.panes}>
          {PANES.map((pane, index) => (
            <Pane
              key={pane.id}
              pane={pane}
              title={intl.formatMessage({ id: VIEW_TITLES[pane.view] })}
              paneRef={(element) => {
                paneRefs.current[index] = element;
              }}
            >
              {views[pane.view]}
            </Pane>
          ))}
        </div>
      </BaseStyles>
    </ThemeProvider>
  );
}

interface PaneProps {
  pane: PaneConfig;
  title: string;
  paneRef(element: HTMLElement | null): void;
  children: ReactNode;
}

function Pane({ pane, title, paneRef, children }: PaneProps) {
  const headingId = useId();
  const Landmark = pane.landmark;
  return (
    <Landmark
      ref={paneRef}
      id={`pane-${pane.id}`}
      className={styles.pane}
      data-pane={pane.id}
      aria-labelledby={headingId}
      tabIndex={-1}
    >
      <Heading as="h2" variant="small" id={headingId} className={styles.paneTitle}>
        {title}
      </Heading>
      {children}
    </Landmark>
  );
}
