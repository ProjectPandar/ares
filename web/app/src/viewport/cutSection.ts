import * as THREE from "three";

export interface CutSectionData {
  fill: Float32Array;
  contour: Float32Array;
}

/** Draws the open cut plane section: grey fill while editing connectors and the white ring. */
export class CutSectionView {
  readonly #fill = new THREE.Group();
  readonly #contour = new THREE.Group();
  readonly #scene: THREE.Scene;

  constructor(scene: THREE.Scene) {
    this.#scene = scene;
    this.#fill.name = "cut-section-fill";
    this.#contour.name = "cut-section-contour";
    scene.add(this.#fill, this.#contour);
  }

  set(section: CutSectionData | null, editing: boolean) {
    for (const group of [this.#fill, this.#contour]) {
      for (const child of [...group.children]) {
        group.remove(child);
        if (child instanceof THREE.Mesh) {
          child.geometry.dispose();
          (child.material as THREE.Material).dispose();
        }
      }
    }
    if (!section) return;
    const make = (positions: Float32Array, color: number, depthTest: boolean, order: number) => {
      if (positions.length < 9) return;
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
      const mesh = new THREE.Mesh(
        geometry,
        new THREE.MeshBasicMaterial({ color, side: THREE.DoubleSide, depthTest, transparent: true }),
      );
      mesh.matrixAutoUpdate = false;
      mesh.renderOrder = order;
      return mesh;
    };
    if (editing) {
      const fill = make(section.fill, 0x404040, true, 9);
      if (fill) this.#fill.add(fill);
    }
    const ring = make(section.contour, 0xffffff, editing, 10);
    if (ring) this.#contour.add(ring);
  }

  dispose() {
    this.set(null, false);
    this.#scene.remove(this.#fill, this.#contour);
  }
}
