import * as THREE from "three";
import { disposeTree } from "./dispose";

type Ref = { object: number; instance: number };

/** Measure raycast, ray, pixel size, selected-volume visibility and overlay state. */
export class ViewportMeasure {
  #overlay: THREE.Object3D | null = null;
  #allowed: Set<string> | null = null;
  #edited: Ref | null = null;
  constructor(
    readonly renderer: THREE.WebGLRenderer,
    readonly camera: THREE.PerspectiveCamera,
    readonly models: THREE.Group,
    readonly scene: THREE.Scene,
    readonly container: HTMLElement,
    readonly render: () => void,
  ) {}
  worldToClient(point: readonly [number, number, number]): [number, number] {
    const projected = new THREE.Vector3(point[0], point[1], point[2]).project(this.camera);
    const rect = this.renderer.domElement.getBoundingClientRect();
    return [rect.left + ((projected.x + 1) / 2) * rect.width, rect.top + ((1 - projected.y) / 2) * rect.height];
  }
  ray(clientX: number, clientY: number): { origin: [number, number, number]; direction: [number, number, number] } {
    const rect = this.renderer.domElement.getBoundingClientRect();
    const pointer = new THREE.Vector2(
      ((clientX - rect.left) / rect.width) * 2 - 1,
      -((clientY - rect.top) / rect.height) * 2 + 1,
    );
    const raycaster = new THREE.Raycaster();
    raycaster.setFromCamera(pointer, this.camera);
    return { origin: raycaster.ray.origin.toArray(), direction: raycaster.ray.direction.toArray() };
  }
  pixelSize(point: readonly [number, number, number]): number {
    const target = new THREE.Vector3(point[0], point[1], point[2]);
    const forward = new THREE.Vector3();
    this.camera.getWorldDirection(forward);
    const depth = target.clone().sub(this.camera.position).dot(forward);
    return (
      (2 * Math.max(depth, 0.001) * Math.tan((this.camera.getEffectiveFOV() * Math.PI) / 360)) /
      this.container.clientHeight
    );
  }
  applyVisibility() {
    const allowed = this.#allowed;
    for (const group of this.models.children) {
      const ref = group.userData.ref as Ref | undefined;
      for (const mesh of group.children) {
        if (!(mesh instanceof THREE.Mesh) || !ref) continue;
        const volume = mesh.userData.volumeIndex as number | undefined;
        const edited = this.#edited;
        const editedMatch = edited !== null && ref.object === edited.object && ref.instance === edited.instance;
        mesh.visible =
          edited !== null
            ? editedMatch
            : !allowed || (volume !== undefined && allowed.has(`${ref.object}/${ref.instance}/${volume}`));
      }
    }
  }
  /** Shows only the selected instance while an editing tool is open; null shows every model. */
  setEditedInstance(ref: Ref | null) {
    this.#edited = ref;
    this.applyVisibility();
    this.render();
  }
  setSelection(selected: number[] | null) {
    this.#allowed =
      selected === null
        ? null
        : new Set(
            Array.from({ length: Math.floor(selected.length / 3) }, (_, index) =>
              selected.slice(index * 3, index * 3 + 3).join("/"),
            ),
          );
    this.applyVisibility();
    this.render();
  }
  setOverlay(root: THREE.Object3D | null) {
    if (this.#overlay) {
      this.scene.remove(this.#overlay);
      disposeTree(this.#overlay);
    }
    this.#overlay = root;
    if (root) this.scene.add(root);
    this.render();
  }
  busy(value: boolean) {
    this.container.style.cursor = value ? "progress" : "";
  }
  hit(
    clientX: number,
    clientY: number,
  ): { target: [number, number, number]; face: number; point: [number, number, number] } | null {
    const rect = this.renderer.domElement.getBoundingClientRect();
    const pointer = new THREE.Vector2(
      ((clientX - rect.left) / rect.width) * 2 - 1,
      -((clientY - rect.top) / rect.height) * 2 + 1,
    );
    const raycaster = new THREE.Raycaster();
    raycaster.setFromCamera(pointer, this.camera);
    const hit = raycaster.intersectObject(this.models, true).find((item) => item.object.visible);
    const ref = hit?.object.parent?.userData.ref as Ref | undefined;
    const volume = hit?.object.userData.volumeIndex as number | undefined;
    if (!hit || hit.faceIndex == null || !ref || volume === undefined) return null;
    return {
      target: [ref.object, ref.instance, volume],
      face: hit.faceIndex,
      point: [hit.point.x, hit.point.y, hit.point.z],
    };
  }
}
