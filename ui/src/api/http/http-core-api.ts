import type { CoreApi } from "../core-api";
import type { ApiError, ApiErrorCode, HintEvent, NextHintRequest } from "../dto.generated";

export interface HttpCoreApiOptions {
  /** Server origin; defaults to the page's own origin. */
  baseUrl?: string;
  /** Injected for tests outside a browser; defaults to the global `fetch`. */
  fetch?: typeof fetch;
}

const transportFailed: ApiError = { code: "transportFailed" };
const cancelled: HintEvent = { kind: "cancelled" };
const errorEvent = (error: ApiError): HintEvent => ({ kind: "error", error });

const errorCodes: ReadonlySet<string> = new Set<ApiErrorCode>([
  "notFound", "invalidRequest", "packLoadFailed", "noAuthoredHint", "consentRequired",
  "consentVersionMismatch", "notSignedIn", "quotaOrEntitlement", "networkUnavailable",
  "providerFailed", "transportFailed", "internal",
]);

function isApiError(value: unknown): value is ApiError {
  return typeof value === "object" && value !== null && "code" in value &&
    typeof value.code === "string" && errorCodes.has(value.code);
}

async function readError(response: Response): Promise<ApiError> {
  try {
    const body: unknown = await response.json();
    if (isApiError(body)) return { code: body.code };
  } catch {
    // Not an ApiError body (for example a 401 from the session guard).
  }
  return transportFailed;
}

function isHintEvent(value: unknown): value is HintEvent {
  if (typeof value !== "object" || value === null || !("kind" in value)) return false;
  switch (value.kind) {
    case "chunk":
      return "markdown" in value && typeof value.markdown === "string" && value.markdown.length > 0 &&
        "level" in value && typeof value.level === "string" &&
        "provenance" in value && typeof value.provenance === "string";
    case "error":
      return "error" in value && isApiError(value.error);
    case "end":
    case "cancelled":
      return true;
    default:
      return false;
  }
}

interface SseFrame {
  event: string;
  data: string;
}

/** Incremental `text/event-stream` parser (WHATWG HTML § 9.2). */
class SseParser {
  #buffer = "";
  #event = "";
  #data: string[] = [];

  push(text: string): SseFrame[] {
    this.#buffer += text;
    const frames: SseFrame[] = [];
    for (;;) {
      const match = /\r\n|\r|\n/.exec(this.#buffer);
      // A lone trailing \r may be the start of \r\n; wait for more input.
      if (!match || (match[0] === "\r" && match.index === this.#buffer.length - 1)) break;
      const line = this.#buffer.slice(0, match.index);
      this.#buffer = this.#buffer.slice(match.index + match[0].length);
      if (line === "") {
        if (this.#data.length > 0) frames.push({ event: this.#event || "message", data: this.#data.join("\n") });
        this.#event = "";
        this.#data = [];
        continue;
      }
      if (line.startsWith(":")) continue;
      const colon = line.indexOf(":");
      const field = colon === -1 ? line : line.slice(0, colon);
      let value = colon === -1 ? "" : line.slice(colon + 1);
      if (value.startsWith(" ")) value = value.slice(1);
      if (field === "event") this.#event = value;
      else if (field === "data") this.#data.push(value);
    }
    return frames;
  }
}

/**
 * `CoreApi` over the local web server (ADR-0015): JSON requests and an SSE
 * hint stream. The session cookie is sent by the browser (same origin).
 */
export function createHttpCoreApi(options: HttpCoreApiOptions = {}): CoreApi {
  const fetchImpl = options.fetch ?? globalThis.fetch.bind(globalThis);
  const base = options.baseUrl ?? "";

  async function send(method: string, path: string, body?: unknown, signal?: AbortSignal) {
    const init: RequestInit = { method, credentials: "same-origin", signal };
    if (body !== undefined) {
      init.headers = { "content-type": "application/json" };
      init.body = JSON.stringify(body);
    }
    return fetchImpl(`${base}/api${path}`, init);
  }

  async function call<T>(method: string, path: string, body?: unknown): Promise<T> {
    let response: Response;
    try {
      response = await send(method, path, body);
    } catch {
      throw transportFailed;
    }
    if (!response.ok) throw await readError(response);
    if (response.status === 204) return undefined as T;
    try {
      return (await response.json()) as T;
    } catch {
      throw transportFailed;
    }
  }

  async function* nextHint(request: NextHintRequest, signal?: AbortSignal): AsyncGenerator<HintEvent> {
    if (signal?.aborted) {
      yield cancelled;
      return;
    }
    const controller = new AbortController();
    const abort = () => controller.abort();
    signal?.addEventListener("abort", abort, { once: true });
    try {
      let response: Response;
      try {
        response = await send("POST", "/hints", request, controller.signal);
      } catch {
        yield signal?.aborted ? cancelled : errorEvent(transportFailed);
        return;
      }
      if (!response.ok || !response.body) {
        yield errorEvent(response.ok ? transportFailed : await readError(response));
        return;
      }
      const reader = response.body.pipeThrough(new TextDecoderStream()).getReader();
      const parser = new SseParser();
      for (;;) {
        if (signal?.aborted) {
          yield cancelled;
          return;
        }
        let read: ReadableStreamReadResult<string>;
        try {
          read = await reader.read();
        } catch {
          yield signal?.aborted ? cancelled : errorEvent(transportFailed);
          return;
        }
        // The stream closed before a terminal frame: truncated, not finished.
        if (read.done) {
          yield errorEvent(transportFailed);
          return;
        }
        for (const frame of parser.push(read.value)) {
          if (frame.event !== "hint") continue;
          if (signal?.aborted) {
            yield cancelled;
            return;
          }
          let event: unknown;
          try {
            event = JSON.parse(frame.data);
          } catch {
            event = undefined;
          }
          if (!isHintEvent(event)) {
            yield errorEvent(transportFailed);
            return;
          }
          yield event;
          if (event.kind !== "chunk") return;
        }
      }
    } finally {
      signal?.removeEventListener("abort", abort);
      // Closing the connection makes the server drop the core stream.
      controller.abort();
    }
  }

  return {
    listPacks: () => call("GET", "/packs"),
    getExercise: (id) => call("GET", `/exercises/${encodeURIComponent(id)}`),
    nextHint,
    recordProgress: (request) => call("POST", "/progress", request),
    consentStatus: () => call("GET", "/consent"),
    giveConsent: (request) => call("POST", "/consent", request),
    withdrawConsent: () => call("DELETE", "/consent"),
  };
}
