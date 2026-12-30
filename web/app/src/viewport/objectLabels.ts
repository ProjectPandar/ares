import type { Scene } from "@ares-slicer/wasm";
import * as THREE from "three";
import type { SelectionKey } from "../state/selectionTransform";

/** `GLCanvas3D::Labels::render` (`GLCanvas3D.cpp:879-1020`): object name labels over the current plate instances. */
export class ObjectLabels {
  readonly #root = document.createElement("div");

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
    this.#root.replaceChildren(
      ...rows.map((row) => {
        const label = document.createElement("div");
        label.className = row.selected ? "object-label selected" : "object-label";
        label.textContent = row.text;
        label.style.left = `${row.x}px`;
        label.style.top = `${row.y}px`;
        return label;
      }),
    );
  }

  dispose() {
    this.#root.remove();
  }
}
