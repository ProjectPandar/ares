import type { BrimEarsView } from "@ares-slicer/wasm";
import * as THREE from "three";
import { BrimEarsOverlay, type SelectionRectangle } from "./overlay";

export type BrimEarsModifier = "shift" | "alt" | "none";

export interface BrimEarsHandlers {
  add(position: [number, number, number]): void;
  select(index: number, modifier: BrimEarsModifier): void;
  selectRange(indices: readonly number[], deselect: boolean): void;
  clearSelection(): void;
  deleteAt(index: number): void;
  dragStart(index: number | null): void;
  dragTo(position: [number, number, number]): void;
  dragEnd(): void;
  wheelRadius(up: boolean): void;
  finishRadius(): void;
}

type Drag = { index: number };

/**
 * `GLGizmoBrimEars`'s canvas gestures: hover and add on model parts, ear selection and dragging,
 * the shift/alt selection rectangle, right-click removal and Ctrl+wheel radius changes.
 */
export class BrimEarsTool {
  readonly overlay: BrimEarsOverlay;
  readonly #camera: THREE.PerspectiveCamera;
  #canvas: HTMLCanvasElement | null = null;
  #handlers: BrimEarsHandlers | null = null;
  #drag: Drag | null = null;
  #rectangle: SelectionRectangle | null = null;

  constructor(
    camera: THREE.PerspectiveCamera,
    scene: THREE.Scene,
    models: THREE.Group,
    container: HTMLElement,
    render: () => void,
  ) {
    this.#camera = camera;
    this.overlay = new BrimEarsOverlay(scene, camera, models, container, render);
  }

  get view() {
    return this.overlay.view;
  }

  setHandlers(handlers: BrimEarsHandlers | null) {
    this.#handlers = handlers;
  }

  setView(view: BrimEarsView | null) {
    this.overlay.setView(view);
  }

  refresh() {
    this.overlay.refresh();
  }

  attach(canvas: HTMLCanvasElement, signal: AbortSignal) {
    this.#canvas = canvas;
    canvas.addEventListener("pointermove", (event) => this.#move(event), {
      capture: true,
      signal,
    });
    canvas.addEventListener("pointerdown", (event) => this.#down(event), {
      capture: true,
      signal,
    });
    canvas.addEventListener("pointerup", (event) => this.#up(event), {
      capture: true,
      signal,
    });
    canvas.addEventListener("pointercancel", (event) => this.#up(event, true), {
      capture: true,
      signal,
    });
    canvas.addEventListener("pointerleave", () => this.overlay.setHover(null, null), { signal });
    canvas.addEventListener(
      "wheel",
      (event) => {
        if (!this.view || !(event.ctrlKey || event.metaKey)) return;
        event.preventDefault();
        event.stopImmediatePropagation();
        this.#handlers?.wheelRadius(event.deltaY < 0);
      },
      { capture: true, passive: false, signal },
    );
    canvas.addEventListener("contextmenu", (event) => this.view && event.preventDefault(), { signal });
  }

  dispose() {
    this.overlay.dispose();
  }

  #ray(event: PointerEvent): THREE.Raycaster {
    const bounds = this.#canvas!.getBoundingClientRect();
    const pointer = new THREE.Vector2(
      ((event.clientX - bounds.left) / bounds.width) * 2 - 1,
      -((event.clientY - bounds.top) / bounds.height) * 2 + 1,
    );
    const raycaster = new THREE.Raycaster();
    raycaster.setFromCamera(pointer, this.#camera);
    return raycaster;
  }

  #hover(ray: THREE.Raycaster) {
    const hovered = this.overlay.hitEntry(ray);
    this.overlay.setHover(hovered, hovered === null ? this.overlay.hitModel(ray) : null);
  }

  #move(event: PointerEvent) {
    if (!this.view) return;
    if (this.#rectangle) {
      this.#rectangle.x1 = event.clientX;
      this.#rectangle.y1 = event.clientY;
      this.overlay.setRectangle(this.#rectangle);
      return;
    }
    const ray = this.#ray(event);
    this.#hover(ray);
    if (this.#drag) {
      event.stopImmediatePropagation();
      event.preventDefault();
      const hit = this.overlay.hitModel(ray);
      if (hit) this.#handlers?.dragTo(hit);
    }
  }

  #down(event: PointerEvent) {
    const view = this.view;
    const handlers = this.#handlers;
    if (!view || !handlers) return;
    handlers.finishRadius();
    const ray = this.#ray(event);
    this.#hover(ray);
    const hovered = this.overlay.hitEntry(ray);
    const ctrl = event.ctrlKey || event.metaKey;
    if (event.button === 0) {
      if (event.shiftKey || event.altKey || ctrl) {
        event.stopImmediatePropagation();
        event.preventDefault();
        if (hovered !== null) {
          handlers.select(hovered, event.altKey ? "alt" : "shift");
        } else if (event.shiftKey || event.altKey) {
          this.#rectangle = {
            x0: event.clientX,
            y0: event.clientY,
            x1: event.clientX,
            y1: event.clientY,
            deselect: event.altKey,
          };
          this.overlay.setRectangle(this.#rectangle);
          this.#canvas?.setPointerCapture(event.pointerId);
        }
        return;
      }
      if (hovered !== null) {
        event.stopImmediatePropagation();
        event.preventDefault();
        this.#drag = { index: hovered };
        this.#canvas?.setPointerCapture(event.pointerId);
        this.overlay.setDrag(this.#drag);
        handlers.dragStart(hovered);
        return;
      }
      if (view.selectionEmpty) {
        const hit = this.overlay.hitModel(ray);
        if (!hit) return;
        event.stopImmediatePropagation();
        event.preventDefault();
        handlers.add(hit);
      } else {
        event.stopImmediatePropagation();
        event.preventDefault();
        handlers.clearSelection();
      }
      return;
    }
    if (event.button === 2 && !ctrl && hovered !== null) {
      event.stopImmediatePropagation();
      event.preventDefault();
      handlers.deleteAt(hovered);
    }
  }

  #up(event: PointerEvent, canceled = false) {
    const view = this.view;
    const handlers = this.#handlers;
    if (!view || !handlers) return;
    if (this.#canvas?.hasPointerCapture(event.pointerId)) this.#canvas.releasePointerCapture(event.pointerId);
    if (this.#drag) {
      this.#drag = null;
      this.overlay.setDrag(null);
      event.stopImmediatePropagation();
      event.preventDefault();
      if (!canceled) handlers.dragEnd();
      return;
    }
    if (this.#rectangle) {
      const rectangle = this.#rectangle;
      this.#rectangle = null;
      this.overlay.setRectangle(null);
      event.stopImmediatePropagation();
      event.preventDefault();
      if (!canceled) {
        const inside = view.entries
          .map((_, index) => index)
          .filter((index) => this.overlay.insideRectangle(rectangle, index));
        handlers.selectRange(inside, rectangle.deselect);
      }
    }
  }
}
