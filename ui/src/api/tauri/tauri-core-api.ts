import { Channel, invoke } from "@tauri-apps/api/core";
import type { CoreApi } from "../core-api";
import type { HintEvent, NextHintRequest } from "../dto.generated";
import { cancelled, errorEvent, isApiError, isHintEvent, transportFailed } from "../wire.ts";

export { isTauri } from "@tauri-apps/api/core";

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    // Commands reject with an ApiError; anything else (a denied permission,
    // an undeserializable argument) is a transport failure.
    throw isApiError(error) ? { code: error.code } : transportFailed;
  }
}

/**
 * `next_hint` sends each event on a per-call channel and resolves with the
 * number it sent; `cancel_hint` stops it. The channel and the reply are
 * separate IPC messages, so the stream ends when the terminal event arrives,
 * or when every sent event has arrived without one (truncated).
 */
async function* streamHint(request: NextHintRequest, signal: AbortSignal): AsyncGenerator<HintEvent> {
  if (signal.aborted) {
    yield cancelled;
    return;
  }
  const received: unknown[] = [];
  let wake: (() => void) | undefined;
  const notify = () => {
    wake?.();
    wake = undefined;
  };
  const channel = new Channel<unknown>((message) => {
    received.push(message);
    notify();
  });
  let reply: { sent: number } | "failed" | undefined;
  invoke<unknown>("next_hint", { request, onEvent: channel }).then(
    (sent) => {
      reply = typeof sent === "number" ? { sent } : "failed";
      notify();
    },
    () => {
      reply = "failed";
      notify();
    },
  );
  let delivered = 0;
  let finished = false;
  let cancelSent = false;
  // Stop the producer if the command is still running. Abort sends this at
  // once, so it reaches the shell even if the consumer never reads again.
  const cancelStream = () => {
    if (cancelSent || finished || reply !== undefined) return;
    cancelSent = true;
    invoke("cancel_hint", { stream: channel.id }).catch(() => {});
  };
  const onAbort = () => {
    cancelStream();
    notify();
  };
  signal.addEventListener("abort", onAbort, { once: true });
  try {
    for (;;) {
      if (signal.aborted) {
        yield cancelled;
        return;
      }
      if (delivered < received.length) {
        const event = received[delivered++];
        if (!isHintEvent(event)) {
          yield errorEvent(transportFailed);
          return;
        }
        if (event.kind !== "chunk") finished = true;
        yield event;
        if (finished) return;
        continue;
      }
      if (reply === "failed" || (reply && delivered >= reply.sent)) {
        yield errorEvent(transportFailed);
        return;
      }
      await new Promise<void>((resolve) => {
        wake = resolve;
      });
    }
  } finally {
    signal.removeEventListener("abort", onAbort);
    cancelStream();
  }
}

function nextHint(request: NextHintRequest, signal?: AbortSignal): AsyncIterable<HintEvent> {
  return {
    [Symbol.asyncIterator]() {
      const close = new AbortController();
      const stream = streamHint(request, signal ? AbortSignal.any([signal, close.signal]) : close.signal);
      return {
        next: () => stream.next(),
        return: () => {
          // Wake a pending read before the generator processes the queued return.
          close.abort();
          return stream.return(undefined);
        },
      };
    },
  };
}

/** `CoreApi` over Tauri IPC in the desktop app (ADR-0002). */
export function createTauriCoreApi(): CoreApi {
  return {
    listPacks: () => call("list_packs"),
    getExercise: (id) => call("get_exercise", { id }),
    nextHint,
    recordProgress: async (request) => {
      await call("record_progress", { request });
    },
    consentStatus: () => call("consent_status"),
    giveConsent: (request) => call("give_consent", { request }),
    withdrawConsent: () => call("withdraw_consent"),
  };
}
