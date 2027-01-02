import * as THREE from "three";

/** One core sinking contour: flat xyz triangles of a volume instance in world coordinates. */
export type SinkingContourEntry = {
  object: number;
  volume: number;
  instance: number;
  vertices: Float32Array;
};

type HoverTarget = { object: number; volume: number; instance: number };

/** White sinking contours of the parts below the bed plane (`3DScene.cpp:1262-1283,1376-1394`). */
export class SinkingContours extends THREE.Group {
  readonly #meshes = new Map<string, THREE.Mesh>();
  #hovered: HoverTarget | null = null;
  #hoveredSelected = false;
  #signature: string | null = null;
  #editedObject: number | null = null;

  get size() {
    return this.#meshes.size;
  }

  set(entries: readonly SinkingContourEntry[] | null) {
    const signature = signatureOf(entries);
    if (signature === this.#signature) return false;
    this.#signature = signature;
    for (const mesh of this.#meshes.values()) {
      mesh.geometry.dispose();
      (mesh.material as THREE.Material).dispose();
    }
    this.#meshes.clear();
    this.clear();
    for (const entry of entries ?? []) {
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute("position", new THREE.BufferAttribute(entry.vertices, 3));
      const material = new THREE.MeshBasicMaterial({ color: 0xffffff, side: THREE.DoubleSide });
      const mesh = new THREE.Mesh(geometry, material);
      mesh.userData.contour = { object: entry.object, volume: entry.volume, instance: entry.instance };
      mesh.visible = this.#editedObject === null || entry.object === this.#editedObject;
      mesh.renderOrder = 2;
      this.#meshes.set(`${entry.object}:${entry.volume}:${entry.instance}`, mesh);
      this.add(mesh);
    }
    this.#applyDepth();
    return true;
  }

  /** Keeps only the edited object's bed outline while a tool is open; null shows every contour. */
  setEditedObject(object: number | null) {
    if (this.#editedObject === object) return false;
    this.#editedObject = object;
    for (const mesh of this.#meshes.values()) {
      const c = mesh.userData.contour as HoverTarget;
      mesh.visible = object === null || c.object === object;
    }
    return true;
  }

  /** Instances that own a contour, so hover picking only tests those. */
  pickRoots(models: THREE.Group): THREE.Object3D[] {
    const wanted = new Set<string>();
    for (const mesh of this.#meshes.values()) {
      const c = mesh.userData.contour as HoverTarget;
      wanted.add(`${c.object}:${c.instance}`);
    }
    return models.children.filter((group) => {
      const ref = group.userData.ref as { object: number; instance: number } | undefined;
      return ref !== undefined && wanted.has(`${ref.object}:${ref.instance}`);
    });
  }

  /** Hovered part not selected draws all parts of its object instance on top; a selected part only itself. */
  hover(target: HoverTarget | null, selectedPart: boolean): boolean {
    if (
      target?.object === this.#hovered?.object &&
      target?.volume === this.#hovered?.volume &&
      target?.instance === this.#hovered?.instance &&
      selectedPart === this.#hoveredSelected
    ) {
      return false;
    }
    this.#hovered = target;
    this.#hoveredSelected = selectedPart;
    this.#applyDepth();
    return true;
  }

  #applyDepth() {
    for (const mesh of this.#meshes.values()) {
      const c = mesh.userData.contour as HoverTarget;
      const hovered =
        this.#hovered !== null &&
        (this.#hoveredSelected
          ? c.object === this.#hovered.object &&
            c.volume === this.#hovered.volume &&
            c.instance === this.#hovered.instance
          : c.object === this.#hovered.object && c.instance === this.#hovered.instance);
      mesh.renderOrder = hovered ? 1000 : 2;
      const material = mesh.material as THREE.MeshBasicMaterial;
      if (material.depthTest === hovered) material.depthTest = !hovered;
    }
  }

  /** XY drag preview moves the dragged part's line (`m_shift`, `3DScene.cpp:184`); other edits hide it. */
  preview(target: { object: number; instance: number }, delta: THREE.Matrix4) {
    const e = delta.elements;
    const translationOnly =
      e[0] === 1 &&
      e[1] === 0 &&
      e[2] === 0 &&
      e[4] === 0 &&
      e[5] === 1 &&
      e[6] === 0 &&
      e[8] === 0 &&
      e[9] === 0 &&
      e[10] === 1 &&
      e[14] === 0;
    for (const mesh of this.#meshes.values()) {
      const c = mesh.userData.contour as HoverTarget;
      if (c.object !== target.object || c.instance !== target.instance) continue;
      if (translationOnly) {
        mesh.position.set(e[12], e[13], 0);
        mesh.visible = this.#editedObject === null || c.object === this.#editedObject;
      } else {
        mesh.visible = false;
      }
    }
  }

  end(committed: boolean) {
    if (committed) return;
    for (const mesh of this.#meshes.values()) {
      mesh.position.set(0, 0, 0);
      const c = mesh.userData.contour as HoverTarget;
      mesh.visible = this.#editedObject === null || c.object === this.#editedObject;
    }
  }
}

function signatureOf(entries: readonly SinkingContourEntry[] | null): string {
  return (entries ?? [])
    .map((entry) => `${entry.object}:${entry.volume}:${entry.instance}:${Array.from(entry.vertices).join(",")}`)
    .join("|");
}
