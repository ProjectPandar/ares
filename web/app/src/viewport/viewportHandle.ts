import type { Viewport } from "./Viewport";

let active: Viewport | null = null;

export function setActiveViewport(viewport: Viewport | null) {
  active = viewport;
}

export function activeViewportAxes() {
  return active?.cameraAxes() ?? null;
}
