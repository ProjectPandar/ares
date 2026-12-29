import * as THREE from "three";
import type { PreferencesConfig } from "../state/preferences";
import {
  panCameraByDrag,
  recoverFromFreeCamera,
  rotateCameraByDrag,
  wheelZoomDelta,
  zoomCameraByWheel,
} from "./camera";

/**
 * Mouse and wheel camera navigation from GLCanvas3D.cpp:5111-5114 (button mappings),
 * :5395-5426 (rotation with camera_orbit_mult and use_free_camera), :4647-4665 (reverse zoom
 * and zoom_to_mouse), and :5717-5734 (touchpad Alt/Shift hover navigation).
 */
export function attachCameraNavigation(
  canvas: HTMLCanvasElement,
  camera: THREE.PerspectiveCamera,
  target: THREE.Vector3,
  preferences: () => PreferencesConfig,
  enabled: () => boolean,
  onOrbit: () => void,
  render: () => void,
  signal: AbortSignal,
) {
  const multiplier = (prefs: PreferencesConfig) => Number(prefs.cameraOrbitMult) || 1;
  const modeFor = (prefs: PreferencesConfig, button: number) => {
    const action =
      button === 0
        ? prefs.leftMouseDragAction
        : button === 1
          ? prefs.middleMouseDragAction
          : prefs.rightMouseDragAction;
    return action === 1 ? "pan" : action === 2 ? "rotate" : "none";
  };

  let drag: { pointerId: number; mode: "pan" | "rotate"; lastX: number; lastY: number } | null = null;
  canvas.addEventListener(
    "pointerdown",
    (event) => {
      if (event.pointerType === "touch" || !enabled()) return;
      const prefs = preferences();
      if (prefs.cameraNavigationStyle === "1") return;
      const mode = modeFor(prefs, event.button);
      if (mode === "none") return;
      if (!prefs.useFreeCamera) recoverFromFreeCamera(camera, target);
      drag = { pointerId: event.pointerId, mode, lastX: event.clientX, lastY: event.clientY };
      onOrbit();
    },
    { signal },
  );
  window.addEventListener(
    "pointermove",
    (event) => {
      if (!drag || event.pointerId !== drag.pointerId) return;
      if (!enabled()) {
        drag = null;
        return;
      }
      const dx = event.clientX - drag.lastX;
      const dy = event.clientY - drag.lastY;
      drag.lastX = event.clientX;
      drag.lastY = event.clientY;
      if (dx === 0 && dy === 0) return;
      const prefs = preferences();
      if (drag.mode === "rotate") {
        rotateCameraByDrag(camera, target, dx, dy, multiplier(prefs), prefs.useFreeCamera);
      } else {
        if (!prefs.useFreeCamera) recoverFromFreeCamera(camera, target);
        panCameraByDrag(camera, target, dx, dy, canvas.clientHeight);
      }
      render();
    },
    { signal },
  );
  const end = (event: PointerEvent) => {
    if (drag?.pointerId === event.pointerId) drag = null;
  };
  window.addEventListener("pointerup", end, { signal });
  window.addEventListener("pointercancel", end, { signal });

  let touchpadLast: { x: number; y: number } | null = null;
  canvas.addEventListener(
    "pointermove",
    (event) => {
      if (event.pointerType === "touch") return;
      const prefs = preferences();
      if (prefs.cameraNavigationStyle !== "1" || !enabled()) {
        touchpadLast = null;
        return;
      }
      const last = touchpadLast;
      touchpadLast = { x: event.clientX, y: event.clientY };
      if (!last || event.altKey === event.shiftKey) return;
      const dx = event.clientX - last.x;
      const dy = event.clientY - last.y;
      if (dx === 0 && dy === 0) return;
      if (event.altKey) {
        rotateCameraByDrag(camera, target, dx, dy, multiplier(prefs), prefs.useFreeCamera);
      } else {
        if (!prefs.useFreeCamera) recoverFromFreeCamera(camera, target);
        panCameraByDrag(camera, target, dx, dy, canvas.clientHeight);
      }
      onOrbit();
      render();
    },
    { signal },
  );

  canvas.addEventListener(
    "wheel",
    (event) => {
      if (event.defaultPrevented || event.altKey || !enabled()) return;
      const prefs = preferences();
      event.preventDefault();
      event.stopImmediatePropagation();
      zoomCameraByWheel(
        camera,
        target,
        wheelZoomDelta(event),
        prefs.reverseMouseWheelZoom,
        prefs.zoomToMouse,
        canvas,
        event.clientX,
        event.clientY,
      );
      onOrbit();
      render();
    },
    { signal, capture: true, passive: false },
  );
}
