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
  finished: boolean;
};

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
  if (packLoadFailed) {
    return <p role="alert">{intl.formatMessage({ id: "tutor.packLoadFailed" })}</p>;
  }
  if (!api || !exerciseId) {
    return <Text as="p" className={styles.muted}>{intl.formatMessage({ id: "tutor.placeholder" })}</Text>;
  }
  return <ExerciseTutor api={api} exerciseId={exerciseId} language={language} simulateAi={simulateAi} />;
}

function ExerciseTutor({ api, exerciseId, language, simulateAi }: {
  api: CoreApi;
  exerciseId: ExerciseId;
  language?: string;
  simulateAi: boolean;
}) {
  const intl = useIntl();
  const [replies, setReplies] = useState<Reply[]>([]);
  const [busy, setBusy] = useState(false);
  const [exhausted, setExhausted] = useState(false);
  const [notice, setNotice] = useState<FormatjsIntl.Message["ids"]>();
  const [saveFailed, setSaveFailed] = useState(false);
  const [retryMode, setRetryMode] = useState<HintMode>();
  const pending = useRef<AbortController | null>(null);
  const nextId = useRef(0);
  const latest = replies.at(-1);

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

    function show(value: Reply) {
      setReplies((previous) => previous.at(-1)?.id === value.id
        ? [...previous.slice(0, -1), value]
        : [...previous, value]);
    }

    function fail(code: ApiErrorCode) {
      if (code === "noAuthoredHint") {
        setExhausted(true);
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
                id: nextId.current++, markdown, provenance, finished: false,
                language: provenance === "authored" ? language ?? null : replyLanguage,
              };
              usageWrite = api.recordProgress({ exerciseId, event: { kind: "hintShown", level, provenance } })
                .catch((error: unknown) => {
                  console.error("Could not record hint usage", error);
                  if (!signal.aborted) setSaveFailed(true);
                });
            }
            show(reply);
            continue;
          }
          case "end":
            if (reply) show({ ...reply, finished: true });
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
          <Label>{intl.formatMessage({ id: reply.provenance === "authored" ? "tutor.authored" : "tutor.ai" })}</Label>
          <div lang={reply.language ?? undefined}>
            <MarkdownContent markdown={reply.markdown} streaming={!reply.finished} />
          </div>
        </div>
      ))}
      <div className={styles.visuallyHidden} aria-live="polite" aria-relevant="additions">
        {latest && (
          <div key={latest.id} lang={latest.language ?? undefined}>
            <MarkdownContent
              markdown={latest.markdown}
              streaming={!latest.finished}
              announce={latest.finished ? "finished-reply" : "completed-paragraphs"}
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
