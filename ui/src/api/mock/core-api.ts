import type { CoreApi } from "../core-api";
import type {
  ApiError,
  ApiErrorCode,
  Exercise,
  HintEvent,
  HintLevel,
  NextHintRequest,
  PackSummary,
  ProgressEvent,
} from "../dto.generated";

type Hint = { level: HintLevel; markdown: string };
type SeedExercise = Omit<Exercise, "completed" | "language"> & { hints: readonly Hint[] };
type AiFrame = { kind: "chunk"; markdown: string } | { kind: "end" } | { kind: "error"; error: ApiError };

export interface MockCoreApiOptions {
  pack: Omit<PackSummary, "exercises">;
  exercises: readonly SeedExercise[];
  inventoryVersion: number;
  consentStorage?: Pick<Storage, "getItem" | "setItem" | "removeItem">;
  /** Scripted producer; a pending read must settle when its signal is aborted. */
  produceAiHint: (exerciseId: string, language: string, signal: AbortSignal) => AsyncIterable<AiFrame>;
  onHintStarted?: () => void;
}

function hintError(code: ApiErrorCode): HintEvent {
  return { kind: "error", error: { code } };
}

export const mockConsentStorageKey = "clew.mockConsentVersion";

type MockCoreApi = CoreApi & {
  observeConsentStorageChange(value: string | null): void;
};

export function createMockCoreApi({
  pack, exercises, inventoryVersion, consentStorage, produceAiHint, onHintStarted,
}: MockCoreApiOptions): MockCoreApi {
  const { id: packId, title: packTitle, language } = pack;
  const catalogue = new Map(exercises.map(({ id, title, markdown, hints }) => [
    id, { id, title, markdown, hints: hints.map(hint => ({ ...hint })) },
  ]));
  const progress = new Map<string, ProgressEvent[]>();
  let grant: AbortController | null = null;
  let revocationPending = false;
  const abortGrant = () => {
    grant?.abort();
    grant = null;
  };
  const currentGrant = () => {
    if (consentStorage && !revocationPending) {
      try {
        if (consentStorage.getItem(mockConsentStorageKey) === String(inventoryVersion)) {
          grant ??= new AbortController();
        } else {
          abortGrant();
        }
      } catch (failure) {
        abortGrant();
        throw failure;
      }
    }
    return grant;
  };
  const consentStatus = () => ({ inventoryVersion, granted: currentGrant() !== null });

  function getSeed(id: string) {
    const exercise = catalogue.get(id);
    if (!exercise) throw { code: "notFound" } satisfies ApiError;
    return exercise;
  }

  async function* streamHint(
    { exerciseId, mode, replyLanguage }: NextHintRequest, signal: AbortSignal,
  ): AsyncGenerator<HintEvent, void> {
    if (signal.aborted) {
      yield { kind: "cancelled" };
      return;
    }
    onHintStarted?.();

    const exercise = catalogue.get(exerciseId);
    if (!exercise) {
      yield hintError("notFound");
      return;
    }

    const shown = progress.get(exerciseId)?.filter(event =>
      event.kind === "hintShown" && event.provenance === "authored",
    ).length ?? 0;
    const next = exercise.hints[shown];
    if (mode === "authored") {
      if (!next) {
        yield hintError("noAuthoredHint");
        return;
      }
      yield { kind: "chunk", ...next, provenance: "authored" };
      yield { kind: signal.aborted ? "cancelled" : "end" };
      return;
    }

    let activeGrant: AbortController | null;
    try {
      activeGrant = currentGrant();
    } catch (failure) {
      console.error("Could not check mock consent for an AI hint", failure);
      yield hintError("internal");
      return;
    }
    if (!activeGrant || next) {
      yield hintError(activeGrant ? "invalidRequest" : "consentRequired");
      return;
    }
    signal = AbortSignal.any([signal, activeGrant.signal]);

    let terminal: Exclude<HintEvent, { kind: "chunk" }> = {
      kind: "error", error: { code: "transportFailed" },
    };
    try {
      const producer = produceAiHint(exerciseId, replyLanguage ?? language, signal)[Symbol.asyncIterator]();
      let closing: Promise<void> | undefined;
      const closeProducer = () => closing ??= Promise.resolve().then(async () => {
        await producer.return?.();
      });
      const onAbort = () => {
        // Close even when the consumer is paused between reads. The finally
        // block observes the same promise if iteration later resumes.
        void closeProducer().catch(error => console.error("Could not close the mock hint producer", error));
      };
      signal.addEventListener("abort", onAbort, { once: true });

      try {
        let hasContent = false;
        while (!signal.aborted) {
          const result = await producer.next();
          if (signal.aborted || result.done) break;
          const frame = result.value;
          if (frame.kind !== "chunk") {
            if (frame.kind === "error" || hasContent) terminal = frame;
            break;
          }
          if (frame.markdown.length > 0) {
            hasContent = true;
            yield { ...frame, level: "l1", provenance: "ai" };
          }
        }
      } finally {
        signal.removeEventListener("abort", onAbort);
        await closeProducer();
      }
    } catch (error) {
      if (!signal.aborted) {
        console.error("Mock hint producer failed", error);
        terminal = { kind: "error", error: { code: "providerFailed" } };
      }
    }
    yield signal.aborted ? { kind: "cancelled" } : terminal;
  }

  return {
    observeConsentStorageChange(value) {
      // The persisted value may already reflect a later re-grant.
      if (value !== String(inventoryVersion)) abortGrant();
    },
    async listPacks() {
      return [{ id: packId, title: packTitle, language, exercises: Array.from(
        catalogue.values(), ({ id, title }) => ({ id, title }),
      ) }];
    },
    async getExercise(id) {
      const { title, markdown } = getSeed(id);
      const completed = progress.get(id)?.some(event => event.kind === "completed") ?? false;
      return { id, title, language, markdown, completed };
    },
    nextHint(request, signal) {
      return {
        [Symbol.asyncIterator]() {
          const close = new AbortController();
          const stream = streamHint(request, signal ? AbortSignal.any([signal, close.signal]) : close.signal);
          return {
            next: () => stream.next(),
            return: () => {
              // Wake a pending producer before the generator processes the queued return.
              close.abort();
              return stream.return(undefined);
            },
          };
        },
      };
    },
    async recordProgress({ exerciseId, event }) {
      getSeed(exerciseId);
      const events = progress.get(exerciseId) ?? [];
      events.push({ ...event });
      progress.set(exerciseId, events);
    },
    async consentStatus() {
      return consentStatus();
    },
    async giveConsent(request) {
      if (request.inventoryVersion !== inventoryVersion) {
        throw { code: "consentVersionMismatch" } satisfies ApiError;
      }
      const activeGrant = currentGrant();
      consentStorage?.setItem(mockConsentStorageKey, String(inventoryVersion));
      revocationPending = false;
      grant = activeGrant ?? new AbortController();
      return consentStatus();
    },
    async withdrawConsent() {
      abortGrant();
      revocationPending = true;
      consentStorage?.removeItem(mockConsentStorageKey);
      revocationPending = false;
      return consentStatus();
    },
  };
}
