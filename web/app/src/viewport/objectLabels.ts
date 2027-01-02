import type { Scene } from "@ares-slicer/wasm";
import * as THREE from "three";
import type { SelectionKey } from "../state/selectionTransform";

/** `GLCanvas3D::Labels::render` (`GLCanvas3D.cpp:879-1020`): object name labels over the current plate instances. */
export class ObjectLabels {
  readonly #root = document.createElement("div");
  readonly #labels: HTMLDivElement[] = [];

  constructor(container: HTMLElement) {
    this.#root.className = "object-labels";
    container.appendChild(this.#root);
  }

  update(options: {
    models: THREE.Group;
    scene: Scene | null;
    camera: THREE.PerspectiveCamera;
    keys: readonly SelectionKey[] | null;
    currentPlate: number;
    enabled: boolean;
  }) {
    const { models, scene, camera, keys, currentPlate, enabled } = options;
    if (!enabled || !scene) {
      this.#root.replaceChildren();
      this.#labels.length = 0;
      return;
    }
    const width = this.#root.clientWidth || 1;
    const height = this.#root.clientHeight || 1;
    const plate = scene.plates[currentPlate];
    const rows: { text: string; x: number; y: number; selected: boolean; eyeZ: number }[] = [];
    const projected = new THREE.Vector3();
    models.updateMatrixWorld(true);
    for (const group of models.children) {
      const ref = group.userData.ref as { object?: number; instance?: number } | undefined;
      if (ref?.object === undefined || ref.instance === undefined) continue;
      const object = scene.objects[ref.object];
      const instance = object?.instances[ref.instance];
      if (!object || !instance) continue;
      if (!plate || !plate.instances.some((entry) => entry[0] === instance.id[0] && entry[1] === instance.id[1]))
        continue;
      const box = new THREE.Box3().setFromObject(group);
      if (box.isEmpty()) continue;
      const center = box.getCenter(new THREE.Vector3());
      const eyeZ = center.clone().applyMatrix4(camera.matrixWorldInverse).z;
      projected.copy(center).project(camera);
      const x = (0.5 + 0.5 * projected.x) * width;
      const y = (0.5 - 0.5 * projected.y) * height;
      if (x < 0 || x > width || y < 0 || y > height) continue;
      const selected =
        keys !== null &&
        object.volumes.length > 0 &&
        object.volumes.every((_, volume) =>
          keys.some(
            ([objectIndex, volumeIndex, instanceIndex]) =>
              objectIndex === ref.object && volumeIndex === volume && instanceIndex === ref.instance,
          ),
        );
      const text = object.instances.length > 1 ? `${object.name} (${ref.instance + 1})` : object.name;
      rows.push({ text, x, y, selected, eyeZ });
    }
    rows.sort((left, right) => {
      if (left.selected !== right.selected) return left.selected ? 1 : -1;
      return left.eyeZ - right.eyeZ;
    });
    while (this.#labels.length < rows.length) {
      const label = document.createElement("div");
      this.#root.appendChild(label);
      this.#labels.push(label);
    }
    while (this.#labels.length > rows.length) this.#labels.pop()?.remove();
    rows.forEach((row, index) => {
      const label = this.#labels[index];
      const className = row.selected ? "object-label selected" : "object-label";
      if (label.className !== className) label.className = className;
      if (label.textContent !== row.text) label.textContent = row.text;
      const left = `${row.x}px`;
      const top = `${row.y}px`;
      if (label.style.left !== left) label.style.left = left;
      if (label.style.top !== top) label.style.top = top;
    });
  }

  dispose() {
    this.#root.remove();
  }
}
