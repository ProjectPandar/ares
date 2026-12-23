import type { CoordinateType } from "@ares-slicer/wasm";
import type * as THREE from "three";
import type { Gizmos } from "./gizmos";
import type { EditHandlers } from "./instanceDrag";

/** The selected object, copy and World/Object choice that place and refresh the open gizmo. */
export class SelectionState {
  #object: number | null = null;
  #instance: number | null = null;
  #coordinates: CoordinateType = "world";

  constructor(readonly models: THREE.Group) {}

  get object() {
    return this.#object;
  }

  get instance() {
    return this.#instance;
  }

  get coordinates() {
    return this.#coordinates;
  }

  select(object: number | null, instance: number | null, coordinates: CoordinateType) {
    this.#object = object;
    this.#instance = instance;
    this.#coordinates = coordinates;
  }

  group() {
    return this.models.children.find(
      (node) => node.userData.objectId === this.#object && node.userData.ref.instance === (this.#instance ?? 0),
    );
  }

  refresh(gizmos: Gizmos, edit: EditHandlers | undefined) {
    gizmos.refresh(this.group(), edit?.sphere, edit?.frame, this.#coordinates);
  }
}
