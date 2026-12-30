import type { CoreApi } from "../src/api/core-api";
import type {
  ApiErrorCode,
  HintEvent,
  HintLevel,
  HintProvenance,
  NextHintRequest,
} from "../src/api/dto.generated";

export const contractData = {
  packId: "contract.pt.maths",
  language: "fr",
  authoredExercise: {
    id: "contract.pt.maths:authored",
    markdown: "Soit $u_n = 1/n$. Étudier sa limite.",
    hints: ["Identifiez le terme général.", "Comparez-le à $\\varepsilon$."],
  },
  aiExercise: {
    id: "contract.pt.maths:ai",
    chunks: ["Commencez par ", "isoler $x$."],
  },
} as const;

export type HintScenario = "normal" | "providerError" | "disconnected" | "stalled";

export interface CoreApiFixture {
  api: CoreApi;
  dispose(): void | Promise<void>;
  /** For the stalled fixture, resolves once the adapter's producer has stopped. */
  waitForHintCancellation(): Promise<void>;
}

type CreateFixture = (scenario: HintScenario) => CoreApiFixture | Promise<CoreApiFixture>;
type Chunk = Extract<HintEvent, { kind: "chunk" }>;
type Terminal = Exclude<HintEvent, Chunk>;

const authoredRequest: NextHintRequest = {
  exerciseId: contractData.authoredExercise.id,
  mode: "authored",
  replyLanguage: null,
};
const aiRequest: NextHintRequest = {
  exerciseId: contractData.aiExercise.id,
  mode: "ai",
  replyLanguage: null,
};

function assert(condition: unknown, message: string): asserts condition {
  if (!condition) throw new Error(message);
}

async function rejectsWith(result: Promise<unknown>, code: ApiErrorCode) {
  try {
    await result;
  } catch (error) {
    assert(
      typeof error === "object" && error !== null && "code" in error && error.code === code,
      `expected rejection with ${code}, got ${JSON.stringify(error)}`,
    );
    return;
  }
  throw new Error(`expected rejection with ${code}, but resolved`);
}

async function readHint(events: AsyncIterable<HintEvent>, afterFirstChunk?: () => void) {
  const chunks: Chunk[] = [];
  let terminal: Terminal | undefined;
  for await (const event of events) {
    assert(!terminal, `received ${event.kind} after terminal ${terminal?.kind}`);
    if (event.kind === "chunk") {
      assert(event.markdown.length > 0, "received an empty hint chunk");
      chunks.push(event);
      if (chunks.length === 1) afterFirstChunk?.();
    } else {
      terminal = event;
    }
  }
  assert(terminal, "hint stream closed without a terminal event");
  return { chunks, terminal };
}

function expectChunks(
  chunks: Chunk[],
  markdown: string,
  provenance: HintProvenance,
  level: HintLevel,
) {
  assert(chunks.length > 0, "expected hint content");
  assert(chunks.map((chunk) => chunk.markdown).join("") === markdown, "hint Markdown differs");
  for (const chunk of chunks) {
    assert(chunk.provenance === provenance, `expected ${provenance} provenance, got ${chunk.provenance}`);
    assert(chunk.level === level, `expected hint level ${level}, got ${chunk.level}`);
  }
}

async function grantConsent(api: CoreApi) {
  const { inventoryVersion } = await api.consentStatus();
  const granted = await api.giveConsent({ inventoryVersion });
  assert(granted.granted === true && granted.inventoryVersion === inventoryVersion, "consent not granted");
}

/** Register the returned cases in the adapter's test runner with a per-case timeout. */
export function coreApiContract(createFixture: CreateFixture) {
  function run(scenario: HintScenario, check: (fixture: CoreApiFixture) => Promise<void>) {
    return async () => {
      const fixture = await createFixture(scenario);
      try {
        await check(fixture);
      } finally {
        await fixture.dispose();
      }
    };
  }

  return {
    "lists the seeded pack and reads its exercise by stable ID": run("normal", async ({ api }) => {
      const pack = (await api.listPacks()).find(({ id }) => id === contractData.packId);
      assert(pack?.language === contractData.language, "seeded pack or its language was missing");
      const { id, markdown } = contractData.authoredExercise;
      assert(pack.exercises.some((exercise) => exercise.id === id), "exercise missing from pack");
      const exercise = await api.getExercise(id);
      assert(exercise.id === id, "getExercise returned a different exercise");
      assert(exercise.markdown === markdown, "exercise Markdown differs");
      await rejectsWith(api.getExercise(`${pack.id}:missing`), "notFound");
    }),

    "records completion for the selected exercise only": run("normal", async ({ api }) => {
      const { id } = contractData.authoredExercise;
      assert((await api.getExercise(id)).completed === false, "exercise fixture is already completed");
      await api.recordProgress({ exerciseId: id, event: { kind: "opened" } });
      await api.recordProgress({ exerciseId: id, event: { kind: "completed" } });
      assert((await api.getExercise(id)).completed === true, "completion was not saved");
      assert((await api.getExercise(contractData.aiExercise.id)).completed === false, "another exercise was completed");
    }),

    "serves authored hints verbatim in order without consent, and never falls through to AI": run(
      "normal", async ({ api }) => {
        const levels = ["l1", "l2"] as const;
        assert((await api.consentStatus()).granted === false, "authored fixture unexpectedly consented");
        for (const [index, markdown] of contractData.authoredExercise.hints.entries()) {
          const level = levels[index];
          const { chunks, terminal } = await readHint(api.nextHint(authoredRequest));
          expectChunks(chunks, markdown, "authored", level);
          assert(terminal.kind === "end", `expected end, got ${terminal.kind}`);
          await api.recordProgress({
            exerciseId: authoredRequest.exerciseId,
            event: { kind: "hintShown", level, provenance: "authored" },
          });
        }
        const { chunks, terminal } = await readHint(api.nextHint(authoredRequest));
        assert(chunks.length === 0, "authored request produced content after the ladder");
        assert(terminal.kind === "error" && terminal.error.code === "noAuthoredHint", "expected noAuthoredHint");
      },
    ),

    "gates AI hints on current consent and honors withdrawal": run("normal", async ({ api }) => {
      const initial = await api.consentStatus();
      assert(initial.granted === false && Number.isInteger(initial.inventoryVersion) && initial.inventoryVersion > 0,
        "expected the current inventory version and no consent");
      const assertDenied = async () => {
        const { chunks, terminal } = await readHint(api.nextHint(aiRequest));
        assert(chunks.length === 0, "produced AI content without current consent");
        assert(terminal.kind === "error" && terminal.error.code === "consentRequired", "expected consentRequired");
      };
      await assertDenied();
      await rejectsWith(api.giveConsent({ inventoryVersion: initial.inventoryVersion - 1 }), "consentVersionMismatch");
      await assertDenied();
      await grantConsent(api);
      const early = await readHint(api.nextHint({ ...authoredRequest, mode: "ai" }));
      assert(early.chunks.length === 0, "AI content bypassed the authored ladder");
      assert(early.terminal.kind === "error" && early.terminal.error.code === "invalidRequest",
        "expected invalidRequest for an AI hint before the authored ladder is exhausted");
      const { chunks, terminal } = await readHint(api.nextHint(aiRequest));
      expectChunks(chunks, contractData.aiExercise.chunks.join(""), "ai", "l1");
      assert(chunks.length >= 2, "the fake provider's streamed reply was delivered as one chunk");
      assert(terminal.kind === "end", `expected end, got ${terminal.kind}`);
      const withdrawn = await api.withdrawConsent();
      assert(withdrawn.granted === false && withdrawn.inventoryVersion === initial.inventoryVersion, "consent not withdrawn");
      assert((await api.consentStatus()).granted === false, "withdrawal not reflected in status");
      await assertDenied();
    }),

    "keeps partial text and reports provider failure": failedHint("providerError", "networkUnavailable"),
    "keeps partial text and reports a transport that closes early": failedHint("disconnected", "transportFailed"),

    "cancels a stalled hint after the first chunk and stops the producer": run("stalled", async (fixture) => {
      await grantConsent(fixture.api);
      const controller = new AbortController();
      const events = fixture.api.nextHint(aiRequest, controller.signal);
      const { chunks, terminal } = await readHint(events, () => controller.abort());
      expectChunks(chunks, contractData.aiExercise.chunks[0], "ai", "l1");
      assert(terminal.kind === "cancelled", `expected cancelled, got ${terminal.kind}`);
      await fixture.waitForHintCancellation();
    }),

    "reports cancellation without content when the signal is already aborted": run("normal", async ({ api }) => {
      const controller = new AbortController();
      controller.abort();
      const { chunks, terminal } = await readHint(api.nextHint(authoredRequest, controller.signal));
      assert(chunks.length === 0, "received content after pre-start cancellation");
      assert(terminal.kind === "cancelled", `expected cancelled, got ${terminal.kind}`);
    }),

    "stops the producer when the consumer closes the iterator": run("stalled", async (fixture) => {
      await grantConsent(fixture.api);
      let receivedChunk = false;
      for await (const event of fixture.api.nextHint(aiRequest)) {
        assert(event.kind === "chunk", `expected a chunk before closing, got ${event.kind}`);
        receivedChunk = true;
        break;
      }
      assert(receivedChunk, "stream finished before the consumer could close it");
      await fixture.waitForHintCancellation();
    }),
  };

  function failedHint(scenario: "providerError" | "disconnected", code: ApiErrorCode) {
    return run(scenario, async ({ api }) => {
      await grantConsent(api);
      const { chunks, terminal } = await readHint(api.nextHint(aiRequest));
      expectChunks(chunks, contractData.aiExercise.chunks[0], "ai", "l1");
      assert(terminal.kind === "error" && terminal.error.code === code, `expected terminal error ${code}`);
    });
  }
}
