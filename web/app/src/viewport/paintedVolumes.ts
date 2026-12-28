import type { PaintChannel, PaintedFacets } from "@ares-slicer/wasm";
import * as THREE from "three";

/** A painting press on mesh triangle `triangle` of a model part at `hit` in the part's mesh coordinates. */
export interface PaintPressTarget {
  object: number;
  volume: number;
  instance: number;
  triangle: number;
  hit: [number, number, number];
  /** Shift was held: the press paints state NONE (GLGizmoPainterBase.cpp:905-925). */
  erase: boolean;
  /** 0 left, 2 right. */
  button: number;
  /** World camera position (Circle/Sphere/Capsule cursors). */
  camera: [number, number, number];
  /** Previous press of the same drag on this part. */
  previous?: { triangle: number; hit: [number, number, number] };
}

const PICK_MATERIAL = new THREE.MeshBasicMaterial({ side: THREE.DoubleSide });

const key = (channel: PaintChannel, object: number, volume: number) => `${channel}:${object}:${volume}`;

/**
 * The model parts' Color Painting as GLVolume::simple_render draws it (3DScene.cpp:708-790): one triangle group per
 * state, rebuilt when the painting's timestamp changes, and the painting gizmo's press on the selected object's
 * model parts.
 */
export class PaintedVolumes {
  readonly #painted = new Map<string, { timestamp: number; geometry?: THREE.BufferGeometry }>();
  #onPress?: (target: PaintPressTarget) => void;
  #active: PaintChannel = "color";

  constructor(readonly changed: () => void) {}

  get active() {
    return this.#active;
  }

  setActive(channel: PaintChannel) {
    if (this.#active === channel) return;
    this.#active = channel;
    this.changed();
  }

  /** Sends the presses to `handler` until the returned call. */
  handlePress(handler: (target: PaintPressTarget) => void) {
    this.#onPress = handler;
    return () => {
      if (this.#onPress === handler) this.#onPress = undefined;
    };
  }

  /** The timestamp of the drawn painting of volume `volume` of object `object` on `channel`, 0 when none is drawn. */
  timestamp(object: number, volume: number, channel: PaintChannel) {
    return this.#painted.get(key(channel, object, volume))?.timestamp ?? 0;
  }

  /** Draws `facets` on volume `volume` of object `object` for `channel`; its own mesh draws when they have no leaves or are `null`. */
  set(object: number, volume: number, channel: PaintChannel, facets: PaintedFacets | null) {
    const id = key(channel, object, volume);
    this.#painted.get(id)?.geometry?.dispose();
    if (facets) {
      const geometry = facets.positions.length ? new THREE.BufferGeometry() : undefined;
      geometry?.setAttribute("position", new THREE.BufferAttribute(facets.positions, 3));
      let start = 0;
      facets.counts.forEach((count, state) => {
        if (count) geometry?.addGroup(start * 3, count * 3, state);
        start += count;
      });
      this.#painted.set(id, { timestamp: facets.timestamp, geometry });
    } else {
      this.#painted.delete(id);
    }
    this.changed();
  }

  /** The painted geometry of the model mesh `mesh` on the active channel. */
  geometry(mesh: THREE.Mesh) {
    return this.#painted.get(key(this.#active, mesh.userData.objectId as number, mesh.userData.volumeId as number))
      ?.geometry;
  }

  /**
   * A press on a model part of `selected()` goes to the press handler alone: listening before the orbit, drag and
   * pick handlers, it stops them. The press hits the parts' unpainted meshes, whose triangles the core indexes.
   */
  attach(
    canvas: HTMLCanvasElement,
    camera: THREE.Camera,
    selected: () => THREE.Object3D | undefined,
    signal: AbortSignal,
    constrain?: (event: PointerEvent, start: { x: number; y: number }) => { x: number; y: number },
  ) {
    const raycaster = new THREE.Raycaster();
    const ray = (x: number, y: number) => {
      const rect = canvas.getBoundingClientRect();
      raycaster.setFromCamera(
        new THREE.Vector2(((x - rect.left) / rect.width) * 2 - 1, -((y - rect.top) / rect.height) * 2 + 1),
        camera,
      );
      return raycaster;
    };
    const pick = (event: PointerEvent, x: number, y: number, group: THREE.Object3D): PaintPressTarget | undefined => {
      const picks = group.children
        .filter((node): node is THREE.Mesh => node instanceof THREE.Mesh && node.userData.volumeType === "ModelPart")
        .map((part) => {
          const mesh = new THREE.Mesh(part.userData.baseGeometry as THREE.BufferGeometry, PICK_MATERIAL);
          mesh.matrixWorld.copy(part.matrixWorld);
          mesh.userData.part = part;
          return mesh;
        });
      const hit = ray(x, y).intersectObjects(picks, false)[0];
      if (!hit) return undefined;
      const part = hit.object.userData.part as THREE.Mesh;
      const local = hit.point.applyMatrix4(part.matrixWorld.clone().invert());
      const worldCamera = camera.getWorldPosition(new THREE.Vector3()).toArray();
      return {
        object: part.userData.objectId as number,
        volume: part.userData.volumeId as number,
        instance: (group.userData.ref as { instance?: number } | undefined)?.instance ?? 0,
        triangle: hit.faceIndex!,
        hit: local.toArray(),
        erase: event.shiftKey,
        button: event.button,
        camera: worldCamera,
      };
    };
    let drag:
      { pointerId: number; last: PaintPressTarget; button: number; start: { x: number; y: number } } | undefined;
    canvas.addEventListener(
      "pointerdown",
      (event) => {
        const group = (event.button === 0 || event.button === 2) && this.#onPress ? selected() : undefined;
        if (!group) return;
        const target = pick(event, event.clientX, event.clientY, group);
        if (!target) return;
        event.preventDefault();
        event.stopImmediatePropagation();
        this.#onPress!(target);
        drag = {
          pointerId: event.pointerId,
          last: target,
          button: event.button,
          start: { x: event.clientX, y: event.clientY },
        };
      },
      { signal },
    );
    const move = (event: PointerEvent) => {
      if (!drag || event.pointerId !== drag.pointerId || !this.#onPress) return;
      if ((drag.button === 0 && !(event.buttons & 1)) || (drag.button === 2 && !(event.buttons & 2))) return;
      const group = selected();
      if (!group) return;
      const at = constrain?.(event, drag.start) ?? { x: event.clientX, y: event.clientY };
      const target = pick(event, at.x, at.y, group);
      if (!target) return;
      const previous =
        target.object === drag.last.object && target.volume === drag.last.volume
          ? { triangle: drag.last.triangle, hit: drag.last.hit }
          : undefined;
      drag.last = target;
      this.#onPress({ ...target, previous });
    };
    const stop = (event: PointerEvent) => {
      if (drag?.pointerId === event.pointerId) drag = undefined;
    };
    window.addEventListener("pointermove", move, { signal });
    window.addEventListener("pointerup", stop, { signal });
    window.addEventListener("pointercancel", stop, { signal });
  }
}
