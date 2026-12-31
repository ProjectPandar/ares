import type * as THREE from "three";
import { cmdDown } from "../shell/keys";
import type { RectangleHit } from "../state/selectionRectangle";
import { pickRectangle } from "./rectanglePicking";
import {
  selectionRectangleElement,
  type SelectionRectangle,
  type SelectionRectangleElement,
} from "./selectionRectangle";

export type SelectionRectangleFinalize = (
  hits: RectangleHit[],
  options: { volumeMode: boolean; ctrl: boolean },
) => void;

/**
 * Shift+left rectangle selection in Prepare (`GLCanvas3D::on_mouse` `:5185-5210, 5356-5366,
 * 5509-5516`, Shift/Alt key up `:4499-4516`). The rectangle is drawn as the shared dashed DOM
 * element; picking runs once when the drag ends (button or key released).
 */
export class SelectionRectangleTool {
  readonly #canvas: HTMLCanvasElement;
  readonly #camera: THREE.PerspectiveCamera;
  readonly #models: THREE.Group;
  readonly #renderer: THREE.WebGLRenderer;
  readonly #render: () => void;
  readonly #overlay: SelectionRectangleElement;
  readonly #enabled: () => boolean;
  readonly #canStart: (event: PointerEvent) => boolean;
  readonly #blocked: (event: PointerEvent) => boolean;
  readonly #finalize: SelectionRectangleFinalize;
  #rectangle: SelectionRectangle | null = null;
  #pointerId: number | null = null;
  #volumeMode = false;
  #ignoreLeftUp = false;

  constructor(
    container: HTMLElement,
    canvas: HTMLCanvasElement,
    camera: THREE.PerspectiveCamera,
    models: THREE.Group,
    renderer: THREE.WebGLRenderer,
    render: () => void,
    callbacks: {
      enabled: () => boolean;
      canStart: (event: PointerEvent) => boolean;
      blocked: (event: PointerEvent) => boolean;
      finalize: SelectionRectangleFinalize;
    },
  ) {
    this.#canvas = canvas;
    this.#camera = camera;
    this.#models = models;
    this.#renderer = renderer;
    this.#render = render;
    this.#overlay = selectionRectangleElement(container);
    this.#enabled = callbacks.enabled;
    this.#canStart = callbacks.canStart;
    this.#blocked = callbacks.blocked;
    this.#finalize = callbacks.finalize;
  }

  attach(signal: AbortSignal) {
    this.#canvas.addEventListener(
      "pointerdown",
      (event) => {
        if (event.button !== 0 || !event.shiftKey || !this.#enabled() || this.#blocked(event)) return;
        if (!this.#canStart(event)) return;
        this.#volumeMode = event.altKey;
        this.#rectangle = {
          x0: event.clientX,
          y0: event.clientY,
          x1: event.clientX,
          y1: event.clientY,
          deselect: false,
        };
        this.#ignoreLeftUp = false;
        this.#pointerId = event.pointerId;
        this.#canvas.setPointerCapture(event.pointerId);
        this.#overlay.set(this.#rectangle, this);
        this.#render();
        event.preventDefault();
        event.stopImmediatePropagation();
      },
      { capture: true, signal },
    );
    window.addEventListener(
      "pointermove",
      (event) => {
        if (!this.#rectangle) return;
        this.#rectangle.x1 = event.clientX;
        this.#rectangle.y1 = event.clientY;
        this.#overlay.set(this.#rectangle, this);
        this.#render();
      },
      { capture: true, signal },
    );
    window.addEventListener(
      "pointerup",
      (event) => {
        if (event.button !== 0) return;
        if (!this.#rectangle) {
          if (this.#ignoreLeftUp) {
            this.#ignoreLeftUp = false;
            event.preventDefault();
            event.stopImmediatePropagation();
          }
          return;
        }
        const rectangle = this.#rectangle;
        this.#rectangle = null;
        this.#releasePointer();
        this.#overlay.set(null, this);
        this.#render();
        event.preventDefault();
        event.stopImmediatePropagation();
        if (event.shiftKey) this.#finish(rectangle, cmdDown(event));
      },
      { capture: true, signal },
    );
    window.addEventListener(
      "pointercancel",
      (event) => {
        if (!this.#rectangle) return;
        this.#rectangle = null;
        this.#releasePointer();
        this.#overlay.set(null, this);
        this.#render();
        event.stopImmediatePropagation();
      },
      { capture: true, signal },
    );
    window.addEventListener(
      "keyup",
      (event) => {
        if (!this.#rectangle || (event.key !== "Shift" && event.key !== "Alt")) return;
        const rectangle = this.#rectangle;
        this.#rectangle = null;
        this.#releasePointer();
        this.#overlay.set(null, this);
        this.#ignoreLeftUp = true;
        this.#render();
        event.preventDefault();
        event.stopImmediatePropagation();
        this.#finish(rectangle, cmdDown(event));
      },
      { capture: true, signal },
    );
  }

  #finish(rectangle: SelectionRectangle, ctrl: boolean) {
    const hits = pickRectangle(this.#renderer, this.#camera, this.#models, this.#canvas, rectangle);
    this.#finalize(hits, { volumeMode: this.#volumeMode, ctrl });
  }

  #releasePointer() {
    if (this.#pointerId !== null && this.#canvas.hasPointerCapture(this.#pointerId)) {
      this.#canvas.releasePointerCapture(this.#pointerId);
    }
    this.#pointerId = null;
  }

  clear() {
    this.#rectangle = null;
    this.#ignoreLeftUp = false;
    this.#releasePointer();
    this.#overlay.set(null, this);
    this.#render();
  }

  dispose() {
    this.#overlay.remove();
  }
}
