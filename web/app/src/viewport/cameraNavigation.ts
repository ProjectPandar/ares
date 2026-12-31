import * as THREE from "three";
import type { PreferencesConfig } from "../state/preferences";
import {
  panCameraByDrag,
  recoverFromFreeCamera,
  rotateCameraByDrag,
  tightNearDepth,
  wheelZoomDelta,
  zoomCameraByWheel,
} from "./camera";

export interface CameraNavigationHost {
  canvas: HTMLCanvasElement;
  camera: THREE.PerspectiveCamera;
  /** The camera's look-at target, moved with the camera on orbits and pans. */
  target: THREE.Vector3;
  preferences: () => PreferencesConfig;
  enabled: () => boolean;
  onOrbit: () => void;
  render: () => void;
  /** The scene box used for the tight near plane and zoom limits. */
  sceneBox: () => THREE.Box3;
  /** `_max_bounding_box(true, true, true)` for the near plane. */
  projectionBox: () => THREE.Box3;
  /** `GLCanvas3D::get_camera_orbit_target`: pivot and whether zenith is limited. */
  orbitTarget: (control: boolean) => { pivot: THREE.Vector3; limits: boolean } | null;
  /** `GLCanvas3D::get_camera_pan_anchor`: surface, plate plane, else null for orbit target. */
  panAnchor: (clientX: number, clientY: number) => THREE.Vector3 | null;
}

/**
 * Mouse and wheel camera navigation from GLCanvas3D.cpp:5111-5114 (button mappings),
 * :5395-5426 (rotation with camera_orbit_mult, use_free_camera and orbit pivot),
 * :4647-4665 (reverse zoom and zoom_to_mouse), :5717-5734 (touchpad Alt/Shift hover
 * navigation), :12344-12397 (pan anchor) and Camera.cpp:520-558 (near plane/zoom limits).
 */
export function attachCameraNavigation(host: CameraNavigationHost, signal: AbortSignal) {
  const { canvas, camera, target, preferences, enabled, onOrbit, render } = host;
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
  const releasePointer = (pointerId: number) => {
    if (canvas.hasPointerCapture(pointerId)) canvas.releasePointerCapture(pointerId);
  };
  const orbitAt = (control: boolean, prefs: PreferencesConfig) => {
    if (prefs.useFreeCamera) return { pivot: null as THREE.Vector3 | null, limits: true };
    const found = host.orbitTarget(control);
    return { pivot: found?.pivot ?? null, limits: found?.limits ?? true };
  };

  let drag: {
    pointerId: number;
    mode: "pan" | "rotate";
    lastX: number;
    lastY: number;
    pivot: THREE.Vector3 | null;
    limits: boolean;
    anchor: THREE.Vector3;
  } | null = null;
  canvas.addEventListener(
    "pointerdown",
    (event) => {
      if (event.pointerType === "touch" || !enabled()) return;
      const prefs = preferences();
      if (prefs.cameraNavigationStyle === "1") return;
      const mode = modeFor(prefs, event.button);
      if (mode === "none") return;
      if (!prefs.useFreeCamera) recoverFromFreeCamera(camera, target);
      const orbit = mode === "rotate" ? orbitAt(event.ctrlKey || event.metaKey, prefs) : null;
      drag = {
        pointerId: event.pointerId,
        mode,
        lastX: event.clientX,
        lastY: event.clientY,
        pivot: orbit?.pivot ?? null,
        limits: orbit?.limits ?? true,
        anchor: (mode === "pan" ? host.panAnchor(event.clientX, event.clientY) : null)?.clone() ?? target.clone(),
      };
      canvas.setPointerCapture(event.pointerId);
      onOrbit();
    },
    { signal },
  );
  window.addEventListener(
    "pointermove",
    (event) => {
      if (!drag || event.pointerId !== drag.pointerId) return;
      if (!enabled()) {
        releasePointer(drag.pointerId);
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
        rotateCameraByDrag(camera, target, dx, dy, multiplier(prefs), prefs.useFreeCamera, drag.pivot, drag.limits);
      } else {
        if (!prefs.useFreeCamera) recoverFromFreeCamera(camera, target);
        panCameraByDrag(camera, target, dx, dy, canvas.clientHeight, drag.anchor);
      }
      render();
    },
    { signal },
  );
  const end = (event: PointerEvent) => {
    if (drag?.pointerId === event.pointerId) {
      releasePointer(event.pointerId);
      drag = null;
    }
  };
  window.addEventListener("pointerup", end, { signal });
  window.addEventListener("pointercancel", end, { signal });
  signal.addEventListener("abort", () => {
    if (drag) releasePointer(drag.pointerId);
    drag = null;
  });

  let touchpadLast: { x: number; y: number } | null = null;
  let touchpadAnchor: THREE.Vector3 | null = null;
  canvas.addEventListener(
    "pointermove",
    (event) => {
      if (event.pointerType === "touch") return;
      const prefs = preferences();
      if (prefs.cameraNavigationStyle !== "1" || !enabled()) {
        touchpadLast = null;
        touchpadAnchor = null;
        return;
      }
      const last = touchpadLast;
      touchpadLast = { x: event.clientX, y: event.clientY };
      if (!last || event.altKey === event.shiftKey) {
        touchpadAnchor = null;
        return;
      }
      const dx = event.clientX - last.x;
      const dy = event.clientY - last.y;
      if (event.altKey) {
        touchpadAnchor = null;
        if (dx === 0 && dy === 0) return;
        const orbit = orbitAt(false, prefs);
        rotateCameraByDrag(camera, target, dx, dy, multiplier(prefs), prefs.useFreeCamera, orbit.pivot, orbit.limits);
      } else {
        if (dx === 0 && dy === 0) return;
        if (!touchpadAnchor) {
          if (!prefs.useFreeCamera) recoverFromFreeCamera(camera, target);
          touchpadAnchor = host.panAnchor(last.x, last.y)?.clone() ?? target.clone();
        }
        panCameraByDrag(camera, target, dx, dy, canvas.clientHeight, touchpadAnchor);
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
      const box = host.sceneBox();
      zoomCameraByWheel(
        camera,
        target,
        wheelZoomDelta(event),
        prefs.reverseMouseWheelZoom,
        prefs.zoomToMouse,
        canvas,
        event.clientX,
        event.clientY,
        tightNearDepth(camera, host.projectionBox()),
        box,
      );
      onOrbit();
      render();
    },
    { signal, capture: true, passive: false },
  );
}
