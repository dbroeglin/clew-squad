import assert from "node:assert/strict";
import { test } from "node:test";
import { createMockCoreApi, mockConsentStorageKey } from "../src/api/mock/core-api.ts";
import { contractData, coreApiContract } from "./core-api-contract.ts";

function createFixture(scenario, { levels = ["l1", "l2"], consentStorage, inventoryVersion = 3 } = {}) {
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
    inventoryVersion,
    consentStorage,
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

test("the mock gate persists only current-version consent and removes it on withdrawal", async () => {
  const records = new Map();
  const storage = {
    getItem: key => records.get(key) ?? null,
    setItem: (key, value) => records.set(key, value),
    removeItem: key => records.delete(key),
  };
  const reopened = inventoryVersion => createFixture("normal", { consentStorage: storage, inventoryVersion }).api;
  const aiRequest = { exerciseId: contractData.aiExercise.id, mode: "ai", replyLanguage: null };
  const firstFrame = async (api, request) => {
    for await (const event of api.nextHint(request)) return event;
    assert.fail("expected a hint frame");
  };
  const original = reopened(3);
  assert.deepEqual(await original.consentStatus(), { granted: false, inventoryVersion: 3 });
  assert.deepEqual(await firstFrame(original, aiRequest), {
    kind: "error", error: { code: "consentRequired" },
  });
  assert.equal((await firstFrame(original, {
    ...aiRequest, mode: "authored", exerciseId: contractData.authoredExercise.id,
  })).provenance, "authored");
  await original.giveConsent({ inventoryVersion: 3 });
  const otherWindow = reopened(3);
  assert.deepEqual(await otherWindow.consentStatus(), { granted: true, inventoryVersion: 3 });
  assert.equal((await firstFrame(otherWindow, aiRequest)).provenance, "ai");

  const newer = reopened(4);
  assert.deepEqual(await newer.consentStatus(), { granted: false, inventoryVersion: 4 });
  await assert.rejects(newer.giveConsent({ inventoryVersion: 3 }), { code: "consentVersionMismatch" });
  await newer.giveConsent({ inventoryVersion: 4 });
  assert.deepEqual(await reopened(4).consentStatus(), { granted: true, inventoryVersion: 4 });
  assert.deepEqual(await firstFrame(otherWindow, aiRequest), {
    kind: "error", error: { code: "consentRequired" },
  });
  const newerWindow = reopened(4);
  assert.equal((await newerWindow.consentStatus()).granted, true);
  await newer.withdrawConsent();
  assert.deepEqual(await firstFrame(newer, aiRequest), {
    kind: "error", error: { code: "consentRequired" },
  });
  assert.deepEqual(await reopened(4).consentStatus(), { granted: false, inventoryVersion: 4 });
  assert.deepEqual(await firstFrame(newerWindow, aiRequest), {
    kind: "error", error: { code: "consentRequired" },
  });
});

test("withdrawing consent cancels an active simulated AI hint", { timeout: 1_000 }, async () => {
  const { api, dispose, waitForHintCancellation } = createFixture("stalled");
  try {
    await api.giveConsent({ inventoryVersion: 3 });
    const stream = api.nextHint({
      exerciseId: contractData.aiExercise.id, mode: "ai", replyLanguage: null,
    })[Symbol.asyncIterator]();
    assert.equal((await stream.next()).value.provenance, "ai");
    await api.withdrawConsent();
    await waitForHintCancellation();
    assert.deepEqual((await stream.next()).value, { kind: "cancelled" });
  } finally {
    dispose();
  }
});

test("a queued cross-window withdrawal cancels the old stream even after re-grant", async () => {
  const records = new Map();
  const storage = {
    getItem: key => records.get(key) ?? null,
    setItem: (key, value) => records.set(key, value),
    removeItem: key => records.delete(key),
  };
  const { api } = createFixture("normal", { consentStorage: storage });
  const otherWindow = createFixture("normal", { consentStorage: storage }).api;
  const request = { exerciseId: contractData.aiExercise.id, mode: "ai", replyLanguage: null };
  await otherWindow.giveConsent({ inventoryVersion: 3 });
  const stream = api.nextHint(request)[Symbol.asyncIterator]();
  assert.equal((await stream.next()).value.provenance, "ai");

  await otherWindow.withdrawConsent();
  await otherWindow.giveConsent({ inventoryVersion: 3 });
  api.observeConsentStorageChange(null);
  assert.equal((await api.consentStatus()).granted, true);
  assert.deepEqual((await stream.next()).value, { kind: "cancelled" });
  assert.equal((await Array.fromAsync(api.nextHint(request))).at(-1).kind, "end");
});

test("a failed withdrawal blocks AI until storage removal can be retried", async () => {
  const records = new Map();
  const failure = new Error("storage removal failed");
  let canRemove = false;
  const { api } = createFixture("normal", { consentStorage: {
    getItem: key => records.get(key) ?? null,
    setItem: (key, value) => records.set(key, value),
    removeItem: key => {
      if (!canRemove) throw failure;
      records.delete(key);
    },
  } });
  const request = { exerciseId: contractData.aiExercise.id, mode: "ai", replyLanguage: null };
  await api.giveConsent({ inventoryVersion: 3 });

  await assert.rejects(api.withdrawConsent(), error => error === failure);
  assert.equal(records.get(mockConsentStorageKey), "3");
  assert.equal((await api.consentStatus()).granted, false);
  assert.deepEqual(await Array.fromAsync(api.nextHint(request)), [
    { kind: "error", error: { code: "consentRequired" } },
  ]);

  canRemove = true;
  assert.equal((await api.withdrawConsent()).granted, false);
  assert.equal(records.has(mockConsentStorageKey), false);
  records.set(mockConsentStorageKey, "3");
  assert.equal((await api.consentStatus()).granted, true);
});

test("authored hints at the same level are shown in ladder order before AI is allowed", async () => {
  const { api } = createFixture("normal", { levels: ["l1", "l1"] });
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
