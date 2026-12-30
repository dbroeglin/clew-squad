import assert from "node:assert/strict";
import { test } from "node:test";
import { contractData, coreApiContract } from "./core-api-contract.ts";

const partial = {
  kind: "chunk",
  markdown: contractData.aiExercise.chunks[0],
  level: "l1",
  provenance: "ai",
};
const failed = { kind: "error", error: { code: "networkUnavailable" } };
const failureCase = "keeps partial text and reports provider failure";

function scriptedConsent(statusAfterGrant = { inventoryVersion: 2, granted: true }) {
  let granted = false;
  return {
    consentStatus: async () => granted ? statusAfterGrant : { inventoryVersion: 2, granted: false },
    async giveConsent({ inventoryVersion }) {
      granted = true;
      return { inventoryVersion, granted };
    },
  };
}

function scriptedStream(events, statusAfterGrant) {
  return coreApiContract(() => ({
    api: {
      ...scriptedConsent(statusAfterGrant),
      async *nextHint() {
        yield* events;
      },
    },
    dispose() {},
  }));
}

test("the contract accepts a partial AI reply followed by a typed error", async () => {
  await scriptedStream([partial, failed])[failureCase]();
});

test("the contract rejects missing or stale consent status after a successful grant", async () => {
  for (const status of [
    { inventoryVersion: 2, granted: false },
    { inventoryVersion: 1, granted: true },
  ]) {
    await assert.rejects(
      scriptedStream([partial, failed], status)[failureCase],
      /consent status did not reflect the grant/,
    );
  }
});

test("the contract rejects lost provenance, missing terminal events, and late chunks", async () => {
  await assert.rejects(
    scriptedStream([{ ...partial, provenance: "authored" }, failed])[failureCase],
    /expected ai provenance/,
  );
  await assert.rejects(scriptedStream([partial])[failureCase], /without a terminal event/);
  await assert.rejects(scriptedStream([partial, failed, partial])[failureCase], /after terminal error/);
});

test("the cancellation case verifies producer cleanup, not just a cancelled event", async () => {
  let observedCleanup = false;
  const cases = coreApiContract((scenario) => {
    assert.equal(scenario, "stalled");
    let stopped = false;
    return {
      api: {
        ...scriptedConsent(),
        async *nextHint(_request, signal) {
          yield partial;
          assert.ok(!signal.aborted, "the next read must be pending before the abort");
          await new Promise((resolve) => signal.addEventListener("abort", resolve, { once: true }));
          stopped = true;
          yield { kind: "cancelled" };
        },
      },
      dispose() {},
      async waitForHintCancellation() {
        assert.ok(stopped, "the produced stream must have stopped");
        observedCleanup = true;
      },
    };
  });
  await cases["cancels a stalled hint after the first chunk and stops the producer"]();
  assert.ok(observedCleanup, "the contract must verify cleanup before passing");
});

test("the contract rejects dispatch on a pre-aborted hint even if it yields cancelled", async () => {
  const cases = coreApiContract(() => {
    let started = 0;
    return {
      api: {
        async *nextHint() {
          started++;
          yield { kind: "cancelled" };
        },
      },
      dispose() {},
      hintRequestsStarted: () => started,
    };
  });
  await assert.rejects(cases["does not dispatch when the signal is already aborted"], /was dispatched/);
});
