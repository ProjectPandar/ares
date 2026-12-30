import { connectorTemplate, useCutPlane } from "../state/cutPlane";
import {
  type CutPlaneOverlay,
  type Grabber,
  type Ray,
  type Vec3,
  addVec,
  intersectPlane,
  planeNormal,
} from "./cutPlane";

type DragKind = "move" | "rotate" | "line" | "connector" | "rectangle";

interface Drag {
  kind: DragKind;
  grabber?: Grabber;
  connector?: number;
  startRotation?: [number, number, number, number, number, number, number, number, number];
  startPoint?: Vec3;
  initialCenter?: Vec3;
  begin?: Vec3;
  end?: Vec3;
  rayDirection?: Vec3;
  lastRay?: Ray;
  snapshot?: boolean;
  pendingRay?: Ray;
  pendingShift?: boolean;
  queued?: boolean;
  moved: boolean;
  startScreen?: [number, number];
  endScreen?: [number, number];
  select?: boolean;
  shift?: boolean;
  alt?: boolean;
}

/** Pointer/keyboard gestures of the Cut gizmo (plane grabbers, cut line, connectors). */
export class CutPlaneTool {
  #drag: Drag | null = null;
  #line: { begin: Vec3 } | null = null;
  #gesture = new AbortController();
  #queue: Promise<void> = Promise.resolve();
  #suppressContextMenu = false;

  constructor(
    private readonly overlay: CutPlaneOverlay,
    private readonly container: HTMLElement,
    signal: AbortSignal,
  ) {
    window.addEventListener(
      "pointermove",
      (event) => {
        if (this.#drag || !this.#line) return;
        if (!event.shiftKey) {
          this.#line = null;
          this.overlay.showCutLine(null, null);
          return;
        }
        const ray = this.overlay.ray(event);
        const end = addVec(this.overlay.linePoint(ray), ray.direction);
        this.overlay.showCutLine(this.#line.begin, end);
      },
      { capture: true, signal },
    );
  }

  #relative(event: { clientX: number; clientY: number }): [number, number] {
    const rect = this.container.getBoundingClientRect();
    return [event.clientX - rect.left, event.clientY - rect.top];
  }

  #intercept(event: Event) {
    event.preventDefault();
    event.stopImmediatePropagation();
  }

  #queueWork(work: () => Promise<void>) {
    this.#queue = this.#queue.then(work).catch((error: Error) => useCutPlane.getState().setError(error.message));
  }

  #completeQueued() {
    this.#queueWork(async () => {
      useCutPlane.getState().complete();
    });
  }

  #queueDrag(drag: Drag) {
    if (drag.queued) return;
    drag.queued = true;
    this.#queueWork(async () => {
      try {
        while (drag.pendingRay) {
          const ray = drag.pendingRay;
          const shift = drag.pendingShift ?? false;
          drag.pendingRay = undefined;
          const state = useCutPlane.getState().state;
          if (!state) break;
          if (!drag.snapshot) {
            drag.snapshot = true;
            const name =
              drag.kind === "rotate"
                ? "Rotate cut plane"
                : drag.kind === "connector"
                  ? "Move connector"
                  : "Move cut plane";
            useCutPlane.getState().startGesture(name);
          }
          if (drag.kind === "rotate") {
            await useCutPlane.getState().dragRotate({
              axis: drag.grabber === "x" ? 0 : 1,
              startRotation: drag.startRotation!,
              rayOrigin: ray.origin,
              rayDirection: ray.direction,
            });
          } else if (drag.kind === "connector") {
            const point = intersectPlane(state, ray);
            if (point) await useCutPlane.getState().connectorMove(drag.connector!, point);
          } else if (drag.grabber === "z") {
            const normal = planeNormal(state);
            const start = addVec(state.center, normal.map((value) => value * state.connectionLength) as Vec3);
            await useCutPlane.getState().dragMove({
              axis: 2,
              start,
              rayOrigin: ray.origin,
              rayDirection: ray.direction,
              snap: shift,
            });
          } else {
            await useCutPlane.getState().dragMove({
              axis: 2,
              start: drag.startPoint!,
              rayOrigin: ray.origin,
              rayDirection: ray.direction,
              snap: shift,
            });
            const next = useCutPlane.getState().state;
            if (next) drag.startPoint = intersectPlane(next, ray) ?? drag.startPoint;
          }
        }
      } finally {
        drag.queued = false;
      }
    });
  }

  pointerDown(event: PointerEvent) {
    const store = useCutPlane.getState();
    const state = store.state;
    if (!state || this.#drag) return;
    const ray = this.overlay.ray(event);
    if (event.button === 2) {
      if (store.editing) return;
      this.#intercept(event);
      this.#suppressContextMenu = true;
      this.#queueWork(() => useCutPlane.getState().togglePart(ray.origin, ray.direction));
      return;
    }
    if (event.button !== 0) return;
    if (store.editing) {
      const connector = this.overlay.hitConnector(ray);
      if (connector !== null) {
        this.#intercept(event);
        this.#drag = {
          kind: "connector",
          connector,
          lastRay: ray,
          moved: false,
          startScreen: this.#relative(event),
          shift: event.shiftKey,
          alt: event.altKey,
        };
        this.#follow();
        return;
      }
      if (event.shiftKey || event.altKey) {
        this.#intercept(event);
        const at = this.#relative(event);
        this.#drag = { kind: "rectangle", startScreen: at, endScreen: at, select: event.shiftKey, moved: false };
        this.#follow();
        return;
      }
      const point = intersectPlane(state, ray);
      if (!point) return;
      this.#intercept(event);
      this.#queueWork(() => store.connectorAdd(point, connectorTemplate(store.settings)));
      return;
    }
    if (event.shiftKey) {
      const point = addVec(this.overlay.linePoint(ray), ray.direction);
      const begin = this.#line?.begin ?? point;
      this.#drag = {
        kind: "line",
        begin,
        end: point,
        rayDirection: ray.direction,
        lastRay: ray,
        moved: false,
      };
      this.overlay.showCutLine(begin, point);
      this.#intercept(event);
      this.#follow();
      return;
    }
    const grabber = this.overlay.hitGrabber(ray);
    if (!grabber) return;
    this.#intercept(event);
    if (grabber === "plane") {
      const point = intersectPlane(state, ray);
      if (!point) return;
      this.#drag = {
        kind: "move",
        grabber,
        startPoint: point,
        initialCenter: state.center,
        lastRay: ray,
        moved: false,
      };
    } else if (grabber === "z") {
      this.#drag = { kind: "move", grabber, initialCenter: state.center, lastRay: ray, moved: false };
    } else {
      this.#drag = {
        kind: "rotate",
        grabber,
        startRotation: [...state.rotation] as Drag["startRotation"],
        lastRay: ray,
        moved: false,
      };
    }
    this.#follow();
  }

  #follow() {
    this.#gesture = new AbortController();
    const { signal } = this.#gesture;
    window.addEventListener(
      "pointermove",
      (event) => {
        if (!this.#drag) return;
        this.#intercept(event);
        this.#move(event);
      },
      { capture: true, signal },
    );
    const up = (event: PointerEvent) => {
      this.#intercept(event);
      this.#up(event);
    };
    window.addEventListener("pointerup", up, { capture: true, signal });
    window.addEventListener(
      "pointercancel",
      (event) => {
        this.#intercept(event);
        this.#cancel();
      },
      { capture: true, signal },
    );
  }

  #move(event: PointerEvent) {
    const drag = this.#drag;
    if (!drag) return;
    const ray = this.overlay.ray(event);
    drag.lastRay = ray;
    if (drag.kind === "line") {
      drag.moved = true;
      drag.end = addVec(this.overlay.linePoint(ray), ray.direction);
      this.overlay.showCutLine(drag.begin!, drag.end);
      return;
    }
    if (drag.kind === "rectangle") {
      drag.endScreen = this.#relative(event);
      drag.moved = true;
      this.overlay.showRectangle({
        x0: drag.startScreen![0],
        y0: drag.startScreen![1],
        x1: drag.endScreen[0],
        y1: drag.endScreen[1],
      });
      return;
    }
    if (drag.kind === "rotate") {
      drag.moved = true;
      drag.pendingRay = ray;
      this.#queueDrag(drag);
      return;
    }
    if (drag.kind === "connector") {
      const at = this.#relative(event);
      const moved = drag.moved || Math.hypot(at[0] - drag.startScreen![0], at[1] - drag.startScreen![1]) > 3;
      if (!moved) return;
      drag.moved = true;
      drag.pendingRay = ray;
      this.#queueDrag(drag);
      return;
    }
    drag.moved = true;
    drag.pendingRay = ray;
    drag.pendingShift = event.shiftKey;
    this.#queueDrag(drag);
  }

  #cancel() {
    this.#drag = null;
    this.#gesture.abort();
    this.#line = null;
    this.overlay.showCutLine(null, null);
    this.overlay.showRectangle(null);
    this.#completeQueued();
  }

  #up(event?: PointerEvent) {
    const drag = this.#drag;
    this.#drag = null;
    this.#gesture.abort();
    if (!drag) return;
    const store = useCutPlane.getState();
    if (drag.kind === "line") {
      if (event) {
        const ray = this.overlay.ray(event);
        drag.lastRay = ray;
        drag.end = addVec(this.overlay.linePoint(ray), ray.direction);
      }
      const line = subVecLocal(drag.end!, drag.begin!);
      const length = Math.hypot(line[0], line[1], line[2]);
      if (!drag.moved && !this.#line) {
        this.#line = { begin: drag.begin! };
        this.overlay.showCutLine(drag.begin!, drag.end!);
        return;
      }
      if (length < 3) {
        this.#line = { begin: drag.begin! };
        this.overlay.showCutLine(drag.begin!, drag.end!);
        return;
      }
      this.#line = null;
      this.overlay.showCutLine(null, null);
      const request = {
        begin: drag.begin!,
        end: drag.end!,
        rayDirection: drag.lastRay?.direction ?? drag.rayDirection!,
      };
      this.#queueWork(() => useCutPlane.getState().cutLine(request));
      return;
    }
    if (drag.kind === "rectangle") {
      this.overlay.showRectangle(null);
      const start = drag.startScreen!;
      const end = drag.endScreen ?? start;
      const left = Math.min(start[0], end[0]);
      const right = Math.max(start[0], end[0]);
      const top = Math.min(start[1], end[1]);
      const bottom = Math.max(start[1], end[1]);
      const selected = [...store.selected];
      for (let index = 0; index < store.connectors.length; index++) {
        const point = this.overlay.connectorScreen(index);
        if (!point) continue;
        if (point[0] >= left && point[0] <= right && point[1] >= top && point[1] <= bottom) {
          selected[index] = Boolean(drag.select);
        }
      }
      store.setSelection(selected);
      return;
    }
    if (drag.kind === "connector") {
      if (drag.moved) this.#completeQueued();
      const mode = drag.alt ? "remove" : drag.shift ? "add" : "replace";
      store.selectConnector(drag.connector!, mode);
      return;
    }
    if (drag.kind === "rotate") {
      if (drag.moved) this.#completeQueued();
      return;
    }
    if (drag.grabber === "plane" && !drag.moved) {
      this.#queueWork(() => useCutPlane.getState().flip());
      return;
    }
    if (drag.moved) this.#completeQueued();
  }

  contextMenu(event: MouseEvent) {
    const store = useCutPlane.getState();
    if (!store.state) return;
    const ray = this.overlay.ray(event);
    if (!store.editing) {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (this.#suppressContextMenu) {
        this.#suppressContextMenu = false;
        return;
      }
      this.#queueWork(() => useCutPlane.getState().togglePart(ray.origin, ray.direction));
      return;
    }
    const connector = this.overlay.hitConnector(ray);
    if (connector === null) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    this.#queueWork(() => useCutPlane.getState().connectorRemove(connector));
  }

  keyDown(event: KeyboardEvent) {
    const store = useCutPlane.getState();
    if (!store.state || !store.editing) return;
    if (event.key === "Delete" || event.key === "Backspace") {
      if (!store.selected.some(Boolean)) return;
      event.preventDefault();
      this.#queueWork(() => useCutPlane.getState().removeSelectedConnectors());
    } else if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "a") {
      event.preventDefault();
      store.selectAll();
    }
  }

  dispose() {
    this.#drag = null;
    this.#line = null;
    this.#gesture.abort();
  }
}

function subVecLocal(a: Vec3, b: Vec3): Vec3 {
  return [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
}
