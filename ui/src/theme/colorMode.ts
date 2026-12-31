import { useSyncExternalStore } from "react";

/** "auto" follows the OS setting (FR-UI-04); the others are manual overrides. */
export const COLOR_MODES = ["auto", "light", "dark"] as const;
export type ColorMode = (typeof COLOR_MODES)[number];

const STORAGE_KEY = "clew.colorMode";

export function isColorMode(value: unknown): value is ColorMode {
  return COLOR_MODES.includes(value as ColorMode);
}

export function readColorMode(storage: Pick<Storage, "getItem"> | undefined = safeStorage()): ColorMode {
  try {
    const value = storage?.getItem(STORAGE_KEY);
    return isColorMode(value) ? value : "auto";
  } catch {
    return "auto";
  }
}

// The in-memory value is authoritative; storage only persists it across reloads.
let current: ColorMode | undefined;

export function getColorMode(): ColorMode {
  if (current === undefined) current = readColorMode();
  return current;
}

export function setColorMode(mode: ColorMode): void {
  current = mode;
  try {
    const storage = safeStorage();
    if (mode === "auto") storage?.removeItem(STORAGE_KEY);
    else storage?.setItem(STORAGE_KEY, mode);
  } catch {
    // Persistence is best-effort (e.g. storage blocked or quota exceeded).
  }
  for (const listener of listeners) listener();
}

const listeners = new Set<() => void>();

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useColorMode(): ColorMode {
  return useSyncExternalStore(subscribe, getColorMode, () => "auto");
}

function safeStorage(): Storage | undefined {
  try {
    return typeof localStorage === "undefined" ? undefined : localStorage;
  } catch {
    return undefined;
  }
}
