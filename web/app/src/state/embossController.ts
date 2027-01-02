import type { TextVolumeSettings } from "@ares-slicer/wasm";
import { flushSvg } from "./svgController";

/** The mounted Emboss window's pending edit and outside-click handling. */
export interface EmbossController {
  readonly volumeId: number;
  readonly objectId: number;
  getSettings(): TextVolumeSettings | null;
  /** Finishes the pending debounced edit now. */
  flush(): Promise<void>;
  /** A click in the 3D view: keep/open another text volume, or close (deleting an empty text). */
  pick(hit: { objectId: number; volumeId: number } | null): Promise<"keep" | "select" | "close">;
}

let active: EmbossController | null = null;
let opener: (() => void) | null = null;

export function setEmbossController(controller: EmbossController | null) {
  active = controller;
}

export function embossController(): EmbossController | null {
  return active;
}

export function setEmbossOpener(open: (() => void) | null) {
  opener = open;
}

/** Opens the Emboss window on the selected text volume (menu items after creating one). */
export function requestEmbossOpen() {
  opener?.();
}

/** `.flush()` for Done, T, another gizmo, Preview and slicing. */
export async function flushEmbossText(): Promise<void> {
  await active?.flush();
  await flushSvg();
}
