import assert from "node:assert/strict";
import { test } from "node:test";
import { createMockCoreApi } from "../src/api/mock/core-api.ts";
import { contractData, coreApiContract } from "./core-api-contract.ts";

function createFixture(scenario, levels = ["l1", "l2"]) {
  const { promise: stopped, resolve: stop } = Promise.withResolvers();
  const dispose = new AbortController();
  let started = 0;
  const api = createMockCoreApi({
    pack: { id: contractData.packId, title: "Contract pack", language: contractData.language },
    exercises: [
      {
        ...contractData.authoredExercise,
        title: "Authored exercise",
        hints: contractData.authoredExercise.hints.map((markdown, index) => ({
          markdown,
          level: levels[index],
        })),
      },
      {
        id: contractData.aiExercise.id,
        title: "AI exercise",
        markdown: "Résoudre pour $x$.",
        hints: [],
      },
    ],
    inventoryVersion: 3,
    onHintStarted: () => { started++; },
    async *produceAiHint(exerciseId, language, signal) {
      assert.equal(exerciseId, contractData.aiExercise.id);
      assert.equal(language, contractData.language);
      try {
        const [first, second] = contractData.aiExercise.chunks;
        yield { kind: "chunk", markdown: first };
        if (scenario === "normal") {
          yield { kind: "chunk", markdown: second };
          yield { kind: "end" };
        } else if (scenario === "providerError") {
          yield { kind: "error", error: { code: "networkUnavailable" } };
        } else if (scenario === "throws") {
          throw new Error("Scripted producer exception");
        } else if (scenario === "stalled") {
          const lifetime = AbortSignal.any([signal, dispose.signal]);
          if (!lifetime.aborted) {
            await new Promise(resolve => lifetime.addEventListener("abort", resolve, { once: true }));
          }
        }
      } finally {
        stop();
      }
    },
  });

  return {
    api,
    dispose: () => dispose.abort(),
    hintRequestsStarted: () => started,
    waitForHintCancellation: () => stopped,
  };
}

for (const [name, run] of Object.entries(coreApiContract(createFixture))) {
  test(`mock: ${name}`, { timeout: 1_000 }, run);
}

test("authored hints at the same level are shown in ladder order before AI is allowed", async () => {
  const { api } = createFixture("normal", ["l1", "l1"]);
  const { id: exerciseId, hints } = contractData.authoredExercise;
  const request = { exerciseId, mode: "authored", replyLanguage: null };
  await api.giveConsent({ inventoryVersion: 3 });
  for (const markdown of hints) {
    assert.deepEqual(await Array.fromAsync(api.nextHint({ ...request, mode: "ai" })), [
      { kind: "error", error: { code: "invalidRequest" } },
    ]);
    assert.deepEqual(await Array.fromAsync(api.nextHint(request)), [
      { kind: "chunk", markdown, level: "l1", provenance: "authored" },
      { kind: "end" },
    ]);
    await api.recordProgress({
      exerciseId, event: { kind: "hintShown", level: "l1", provenance: "authored" },
    });
  }
  assert.deepEqual(await Array.fromAsync(api.nextHint(request)), [
    { kind: "error", error: { code: "noAuthoredHint" } },
  ]);
});

test("aborting between reads closes the mock producer before the next read", {
  timeout: 1_000,
}, async () => {
  const fixture = createFixture("stalled");
  try {
    const { api } = fixture;
    await api.giveConsent({ inventoryVersion: (await api.consentStatus()).inventoryVersion });
    const controller = new AbortController();
    const iterator = api.nextHint({
      exerciseId: contractData.aiExercise.id, mode: "ai", replyLanguage: null,
    }, controller.signal)[Symbol.asyncIterator]();
    assert.equal((await iterator.next()).value.kind, "chunk");
    controller.abort();
    await fixture.waitForHintCancellation();
    assert.deepEqual((await iterator.next()).value, { kind: "cancelled" });
    assert.equal((await iterator.next()).done, true);
  } finally {
    fixture.dispose();
  }
});

test("an unexpected producer exception preserves the chunk and yields one typed error", async (t) => {
  t.mock.method(console, "error", () => {});
  const fixture = createFixture("throws");
  try {
    const { api } = fixture;
    await api.giveConsent({ inventoryVersion: (await api.consentStatus()).inventoryVersion });
    const events = await Array.fromAsync(api.nextHint({
      exerciseId: contractData.aiExercise.id, mode: "ai", replyLanguage: null,
    }));
    assert.deepEqual(events, [
      { kind: "chunk", markdown: contractData.aiExercise.chunks[0], provenance: "ai", level: "l1" },
      { kind: "error", error: { code: "providerFailed" } },
    ]);
  } finally {
    fixture.dispose();
  }
});

test("closing the mock iterator also releases a pending read without an external signal", {
  timeout: 1_000,
}, async () => {
  const fixture = createFixture("stalled");
  try {
    const { api } = fixture;
    await api.giveConsent({ inventoryVersion: (await api.consentStatus()).inventoryVersion });
    const iterator = api.nextHint({
      exerciseId: contractData.aiExercise.id, mode: "ai", replyLanguage: null,
    })[Symbol.asyncIterator]();
    assert.equal((await iterator.next()).value.kind, "chunk");
    const pending = iterator.next();
    assert.equal((await iterator.return()).done, true);
    assert.deepEqual((await pending).value, { kind: "cancelled" });
    await fixture.waitForHintCancellation();
  } finally {
    fixture.dispose();
  }
});
