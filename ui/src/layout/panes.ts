import type { ElementType } from "react";

export type PaneId = "sidebar" | "content" | "tutor";
export type ViewId = "courses" | "course" | "tutor";

export interface PaneConfig {
  id: PaneId;
  /** The view shown in this pane; views do not depend on their position. */
  view: ViewId;
  /** Landmark element, so assistive technology can jump between panes. */
  landmark: Extract<ElementType, "section" | "main" | "aside">;
}

/**
 * The single source of truth for the pane layout (FR-UI-03). Change the order,
 * views or widths here; AppShell renders whatever this lists.
 */
export const PANES: readonly PaneConfig[] = [
  { id: "sidebar", view: "courses", landmark: "section" },
  { id: "content", view: "course", landmark: "main" },
  { id: "tutor", view: "tutor", landmark: "aside" },
];

/** Index of the pane that F6 (or Shift+F6 when `backwards`) moves focus to. */
export function nextPaneIndex(current: number, count: number, backwards: boolean): number {
  if (count === 0) return -1;
  if (current < 0) return backwards ? count - 1 : 0;
  return (current + (backwards ? count - 1 : 1)) % count;
}
