import type { CoreApi } from "../api/core-api";
import type { Exercise, ExerciseId } from "../api/dto.generated";

export async function openExercise(api: CoreApi, exerciseId: ExerciseId, signal: AbortSignal) {
  const exercise = await api.getExercise(exerciseId);
  if (signal.aborted) return;
  const openSaveFailed = api.recordProgress({ exerciseId, event: { kind: "opened" } }).then(
    () => false,
    (error: unknown) => {
      console.error("Could not record exercise opening", error);
      return true;
    },
  );
  return { exercise, openSaveFailed };
}

export async function completeExercise(api: CoreApi, exercise: Exercise): Promise<Exercise> {
  if (exercise.completed) return exercise;
  await api.recordProgress({ exerciseId: exercise.id, event: { kind: "completed" } });
  return { ...exercise, completed: true };
}
