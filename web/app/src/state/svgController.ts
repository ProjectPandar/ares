/** The mounted SVG window's pending edit and outside-click handling. */
export interface SvgController {
  readonly volumeId: number;
  readonly objectId: number;
  flush(): Promise<void>;
  /** A click in the 3D view: keep, switch to another SVG volume, or close. */
  pick(hit: { objectId: number; volumeId: number } | null): Promise<"keep" | "select" | "close">;
}

let active: SvgController | null = null;
let opener: (() => void) | null = null;

export function setSvgController(controller: SvgController | null) {
  active = controller;
}

export function svgController(): SvgController | null {
  return active;
}

export function setSvgOpener(open: (() => void) | null) {
  opener = open;
}

/** Opens the SVG window on the selected SVG volume (menu items, Edit SVG, double click). */
export function requestSvgOpen() {
  opener?.();
}

export async function flushSvg(): Promise<void> {
  await active?.flush();
}
