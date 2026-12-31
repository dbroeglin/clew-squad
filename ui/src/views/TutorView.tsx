import { Button, Label, Text } from "@primer/react";
import { useEffect, useRef, useState } from "react";
import { useIntl } from "react-intl";
import type { CoreApi } from "../api/core-api";
import type { ApiErrorCode, ExerciseId, HintMode, HintProvenance } from "../api/dto.generated";
import { MarkdownContent } from "../markdown/MarkdownContent";
import styles from "./views.module.css";

type Reply = {
  id: number;
  markdown: string;
  provenance: HintProvenance;
  language: string | null;
  status: "streaming" | "finished" | "interrupted";
};

type History = { replies: readonly Reply[]; exhausted: boolean };
const emptyHistory: History = { replies: [], exhausted: false };

const errorMessages: Partial<Record<ApiErrorCode, FormatjsIntl.Message["ids"]>> = {
  packLoadFailed: "tutor.packLoadFailed",
  notFound: "tutor.packLoadFailed",
  consentRequired: "tutor.consentRequired",
  notSignedIn: "tutor.notSignedIn",
  quotaOrEntitlement: "tutor.quotaOrEntitlement",
  networkUnavailable: "tutor.networkUnavailable",
  transportFailed: "tutor.transportFailed",
};

export function TutorView({ api, exerciseId, language, simulateAi = false, packLoadFailed = false }: {
  api?: CoreApi;
  exerciseId?: ExerciseId;
  language?: string;
  simulateAi?: boolean;
  packLoadFailed?: boolean;
}) {
  const intl = useIntl();
  const [history, setHistory] = useState(() => new Map<ExerciseId, History>());
  if (packLoadFailed) {
    return <p role="alert">{intl.formatMessage({ id: "tutor.packLoadFailed" })}</p>;
  }
  if (!api || !exerciseId) {
    return <Text as="p" className={styles.muted}>{intl.formatMessage({ id: "tutor.placeholder" })}</Text>;
  }
  function updateHistory(id: ExerciseId, update: (entry: History) => History) {
    setHistory((previous) => new Map(previous).set(id, update(previous.get(id) ?? emptyHistory)));
  }

  const { replies, exhausted } = history.get(exerciseId) ?? emptyHistory;
  return (
    <ExerciseTutor
      key={exerciseId}
      api={api}
      exerciseId={exerciseId}
      language={language}
      simulateAi={simulateAi}
      replies={replies}
      exhausted={exhausted}
      markExhausted={() => updateHistory(exerciseId, (entry) => ({ ...entry, exhausted: true }))}
      saveReply={(reply) => updateHistory(exerciseId, (entry) => {
        const replies = [...entry.replies];
        replies[reply.id] = reply;
        return { ...entry, replies };
      })}
    />
  );
}

function ExerciseTutor({ api, exerciseId, language, simulateAi, replies, exhausted, markExhausted, saveReply }: {
  api: CoreApi;
  exerciseId: ExerciseId;
  language?: string;
  simulateAi: boolean;
  replies: readonly Reply[];
  exhausted: boolean;
  markExhausted(): void;
  saveReply(reply: Reply): void;
}) {
  const intl = useIntl();
  const [announcing, setAnnouncing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<FormatjsIntl.Message["ids"]>();
  const [saveFailed, setSaveFailed] = useState(false);
  const [retryMode, setRetryMode] = useState<HintMode>();
  const pending = useRef<AbortController | null>(null);
  const latest = announcing ? replies.at(-1) : undefined;

  useEffect(() => () => pending.current?.abort(), []);

  async function requestHint(mode: HintMode) {
    if (pending.current || (mode === "authored" && exhausted) || (mode === "ai" && !simulateAi)) return;
    const controller = new AbortController();
    pending.current = controller;
    setBusy(true);
    setNotice(undefined);
    setRetryMode(undefined);
    setSaveFailed(false);
    const { signal } = controller;
    const replyLanguage = mode === "ai" ? intl.locale : null;
    let reply: Reply | undefined;
    let usageWrite: Promise<void> | undefined;

    function fail(code: ApiErrorCode) {
      if (code === "noAuthoredHint") {
        markExhausted();
      } else {
        setNotice(errorMessages[code] ?? "tutor.failed");
        if (code === "networkUnavailable" || code === "transportFailed") setRetryMode(mode);
      }
    }

    try {
      for await (const event of api.nextHint({ exerciseId, mode, replyLanguage }, signal)) {
        if (signal.aborted) return;
        switch (event.kind) {
          case "chunk": {
            const { markdown, level, provenance } = event;
            if (reply) {
              reply = { ...reply, markdown: reply.markdown + markdown };
            } else {
              reply = {
                id: replies.length, markdown, provenance, status: "streaming",
                language: provenance === "authored" ? language ?? null : replyLanguage,
              };
              setAnnouncing(true);
              usageWrite = api.recordProgress({ exerciseId, event: { kind: "hintShown", level, provenance } })
                .catch((error: unknown) => {
                  console.error("Could not record hint usage", error);
                  if (!signal.aborted) setSaveFailed(true);
                });
            }
            saveReply(reply);
            continue;
          }
          case "end":
            if (reply) {
              reply = { ...reply, status: "finished" };
              saveReply(reply);
            }
            break;
          case "error":
            fail(event.error.code);
            break;
          case "cancelled":
            setNotice("tutor.cancelled");
            break;
        }
        return;
      }
      if (!signal.aborted) fail("transportFailed");
    } catch (error) {
      if (!signal.aborted) {
        console.error("Could not request a hint", error);
        fail("transportFailed");
      }
    } finally {
      if (reply?.status === "streaming") saveReply({ ...reply, status: "interrupted" });
      // The next authored request must see the preceding hint's progress.
      await usageWrite;
      pending.current = null;
      if (!signal.aborted) setBusy(false);
    }
  }

  return (
    <div className={styles.tutor}>
      <Button aria-disabled={busy || exhausted} onClick={() => void requestHint("authored")}>
        {intl.formatMessage({ id: "tutor.next" })}
      </Button>
      {replies.map((reply) => (
        <div className={styles.reply} key={reply.id}>
          <div className={styles.replyLabels}>
            <Label>{intl.formatMessage({ id: reply.provenance === "authored" ? "tutor.authored" : "tutor.ai" })}</Label>
            {reply.status === "interrupted" && <Label variant="attention">
              {intl.formatMessage({ id: "tutor.incomplete" })}
            </Label>}
          </div>
          <div lang={reply.language ?? undefined}>
            <MarkdownContent markdown={reply.markdown} streaming={reply.status !== "finished"} />
          </div>
        </div>
      ))}
      <div className={styles.visuallyHidden} aria-live="polite" aria-relevant="additions">
        {latest && (
          <div key={latest.id} lang={latest.language ?? undefined}>
            <MarkdownContent
              markdown={latest.markdown}
              streaming={latest.status !== "finished"}
              announce={latest.status === "finished" ? "finished-reply" : "completed-paragraphs"}
            />
          </div>
        )}
      </div>
      {exhausted && <Text as="p" role="status">{intl.formatMessage({ id: "tutor.exhausted" })}</Text>}
      {busy && <Text as="p" className={styles.muted}>{intl.formatMessage({ id: "tutor.loading" })}</Text>}
      {notice && <p role="alert">{intl.formatMessage({ id: notice })}</p>}
      {saveFailed && <p role="alert">{intl.formatMessage({ id: "tutor.saveFailed" })}</p>}
      {simulateAi && exhausted && (
        <Button aria-disabled={busy} onClick={() => void requestHint("ai")}>
          {intl.formatMessage({ id: retryMode === "ai" ? "tutor.retry" : "tutor.simulate" })}
        </Button>
      )}
      {retryMode === "authored" && (
        <Button aria-disabled={busy} onClick={() => void requestHint("authored")}>
          {intl.formatMessage({ id: "tutor.retry" })}
        </Button>
      )}
    </div>
  );
}
