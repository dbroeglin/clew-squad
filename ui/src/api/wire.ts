import type { ApiError, ApiErrorCode, HintEvent, HintLevel, HintProvenance } from "./dto.generated";

/** Validation of values that crossed a transport, shared by the adapters. */

export const transportFailed: ApiError = { code: "transportFailed" };
export const cancelled: HintEvent = { kind: "cancelled" };
export const errorEvent = (error: ApiError): HintEvent => ({ kind: "error", error });

const errorCodes: ReadonlySet<string> = new Set<ApiErrorCode>([
  "notFound", "invalidRequest", "packLoadFailed", "noAuthoredHint", "consentRequired",
  "consentVersionMismatch", "notSignedIn", "quotaOrEntitlement", "networkUnavailable",
  "providerFailed", "transportFailed", "internal",
]);

const levels: ReadonlySet<unknown> = new Set<HintLevel>(["l1", "l2", "l3", "l4"]);
const provenances: ReadonlySet<unknown> = new Set<HintProvenance>(["authored", "ai"]);

export function isApiError(value: unknown): value is ApiError {
  return typeof value === "object" && value !== null && "code" in value &&
    typeof value.code === "string" && errorCodes.has(value.code);
}

export function isHintEvent(value: unknown): value is HintEvent {
  if (typeof value !== "object" || value === null || !("kind" in value)) return false;
  switch (value.kind) {
    case "chunk":
      return "markdown" in value && typeof value.markdown === "string" && value.markdown.length > 0 &&
        "level" in value && levels.has(value.level) &&
        "provenance" in value && provenances.has(value.provenance);
    case "error":
      return "error" in value && isApiError(value.error);
    case "end":
    case "cancelled":
      return true;
    default:
      return false;
  }
}
