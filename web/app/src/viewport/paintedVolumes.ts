import type { PaintChannel, PaintedFacets } from "@ares-slicer/wasm";
import * as THREE from "three";

/** A Color Painting press on mesh triangle `triangle` of a model part at `hit` in the part's mesh coordinates. */
export interface PaintPressTarget {
  object: number;
  volume: number;
  triangle: number;
  hit: [number, number, number];
  /** Shift was held: the press paints state NONE (GLGizmoPainterBase.cpp:905-925). */
  erase: boolean;
}

const PICK_MATERIAL = new THREE.MeshBasicMaterial({ side: THREE.DoubleSide });

const key = (channel: PaintChannel, object: number, volume: number) => `${channel}:${object}:${volume}`;

/**
 * The model parts' Color Painting as GLVolume::simple_render draws it (3DScene.cpp:708-790): one triangle group per
 * state, rebuilt when the painting's timestamp changes, and the Color Painting gizmo's press on the selected object's
 * model parts.
 */
export class PaintedVolumes {
  readonly #painted = new Map<string, { timestamp: number; geometry?: THREE.BufferGeometry }>();
  #onPress?: (target: PaintPressTarget) => void;

  constructor(readonly changed: () => void) {}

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

  /** The painted geometry of the model mesh `mesh` on `channel`. */
  geometry(mesh: THREE.Mesh, channel: PaintChannel) {
    return this.#painted.get(key(channel, mesh.userData.objectId as number, mesh.userData.volumeId as number))
      ?.geometry;
  }

  /**
   * A left press on a model part of `selected()` goes to the press handler alone: listening before the orbit, drag and
   * pick handlers, it stops them. The press hits the parts' unpainted meshes, whose triangles the core indexes.
   */
  attach(
    canvas: HTMLCanvasElement,
    camera: THREE.Camera,
    selected: () => THREE.Object3D | undefined,
    signal: AbortSignal,
  ) {
    canvas.addEventListener(
      "pointerdown",
      (event) => {
        const group = event.button === 0 && this.#onPress ? selected() : undefined;
        if (!group) return;
        const rect = canvas.getBoundingClientRect();
        const raycaster = new THREE.Raycaster();
        raycaster.setFromCamera(
          new THREE.Vector2(
            ((event.clientX - rect.left) / rect.width) * 2 - 1,
            -((event.clientY - rect.top) / rect.height) * 2 + 1,
          ),
          camera,
        );
        const picks = group.children
          .filter((node): node is THREE.Mesh => node instanceof THREE.Mesh && node.userData.volumeType === "ModelPart")
          .map((part) => {
            const pick = new THREE.Mesh(part.userData.baseGeometry as THREE.BufferGeometry, PICK_MATERIAL);
            pick.matrixWorld.copy(part.matrixWorld);
            pick.userData.part = part;
            return pick;
          });
        const hit = raycaster.intersectObjects(picks, false)[0];
        if (!hit) return;
        event.stopImmediatePropagation();
        const part = hit.object.userData.part as THREE.Mesh;
        const local = hit.point.applyMatrix4(part.matrixWorld.clone().invert());
        this.#onPress!({
          object: part.userData.objectId as number,
          volume: part.userData.volumeId as number,
          triangle: hit.faceIndex!,
          hit: local.toArray(),
          erase: event.shiftKey,
        });
      },
      { signal },
    );
  }
}
