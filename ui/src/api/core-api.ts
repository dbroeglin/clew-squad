import type {
  ConsentStatus,
  Exercise,
  ExerciseId,
  GiveConsentRequest,
  HintEvent,
  NextHintRequest,
  PackSummary,
  RecordProgressRequest,
} from "./dto.generated";

/** Transport-agnostic M1 operations. Unary failures reject with `ApiError`. */
export interface CoreApi {
  listPacks(): Promise<PackSummary[]>;
  getExercise(id: ExerciseId): Promise<Exercise>;
  /**
   * Yields ordered chunks, then exactly one end, error or cancelled event.
   * Abort the signal to cancel; closing the iterator also releases the stream.
   */
  nextHint(request: NextHintRequest, signal?: AbortSignal): AsyncIterable<HintEvent>;
  recordProgress(request: RecordProgressRequest): Promise<void>;
  consentStatus(): Promise<ConsentStatus>;
  giveConsent(request: GiveConsentRequest): Promise<ConsentStatus>;
  withdrawConsent(): Promise<ConsentStatus>;
}
