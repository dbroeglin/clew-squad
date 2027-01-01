import assert from "node:assert/strict";
import { test } from "node:test";
import { completeExercise, openExercise } from "../src/views/exerciseProgress.ts";

const exerciseId = "sample/exercise";

test("the course progress flow records opening and completion, and preserves completion on reopen", async () => {
  const writes = [];
  let completed = false;
  const api = {
    async getExercise(id) { return { id, completed }; },
    async recordProgress(request) {
      writes.push(request);
      if (request.event.kind === "completed") completed = true;
    },
  };
  const { signal } = new AbortController();

  const first = await openExercise(api, exerciseId, signal);
  assert.equal(first.exercise.completed, false);
  assert.equal((await completeExercise(api, first.exercise)).completed, true);

  const reopened = await openExercise(api, exerciseId, signal);
  assert.equal(reopened.exercise.completed, true);
  await completeExercise(api, reopened.exercise);
  assert.deepEqual(writes, [
    { exerciseId, event: { kind: "opened" } },
    { exerciseId, event: { kind: "completed" } },
    { exerciseId, event: { kind: "opened" } },
  ]);
});

test("an unsuccessful or abandoned exercise load does not record an opening", async () => {
  const writes = [];
  const controller = new AbortController();
  const api = {
    async getExercise(id) {
      if (id === "missing") throw new Error("not found");
      controller.abort();
      return { id, completed: false };
    },
    async recordProgress(request) { writes.push(request); },
  };

  await assert.rejects(openExercise(api, "missing", controller.signal), /not found/);
  assert.equal(await openExercise(api, exerciseId, controller.signal), undefined);
  assert.deepEqual(writes, []);
});

test("a failed opening write does not hide the exercise, and a failed completion stays incomplete", async (t) => {
  const log = t.mock.method(console, "error", () => {});
  const exercise = { id: exerciseId, completed: false };
  const api = {
    async getExercise() { return exercise; },
    async recordProgress() { throw new Error("save failed"); },
  };

  const result = await openExercise(api, exerciseId, new AbortController().signal);
  assert.deepEqual(result, { exercise, openSaveFailed: true });
  assert.equal(log.mock.callCount(), 1);
  await assert.rejects(completeExercise(api, exercise), /save failed/);
  assert.equal(exercise.completed, false);
});
