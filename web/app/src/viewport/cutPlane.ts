import type { CutPlaneState } from "@ares-slicer/wasm";
import * as THREE from "three";
import { disposeTree } from "./dispose";

/** `GLGizmoCut3D::render_cut_plane` (`GLGizmoCut.cpp:1124-1168`): the translucent cut quad. */
export class CutPlaneOverlay {
  #group: THREE.Group | null = null;
  readonly #material: THREE.MeshBasicMaterial;
  readonly #line: THREE.LineBasicMaterial;

  constructor(
    private readonly scene: THREE.Scene,
    private readonly container: HTMLElement,
    private readonly render: () => void,
  ) {
    this.#material = new THREE.MeshBasicMaterial({
      color: 0x4da3ff,
      transparent: true,
      opacity: 0.22,
      side: THREE.DoubleSide,
      depthWrite: false,
    });
    this.#line = new THREE.LineBasicMaterial({ color: 0x4da3ff, transparent: true, opacity: 0.9 });
  }

  set(state: CutPlaneState | null) {
    if (this.#group) {
      this.scene.remove(this.#group);
      disposeTree(this.#group);
      this.#group = null;
    }
    if (!state) {
      delete this.container.dataset.cutPlane;
      this.render();
      return;
    }
    const size = state.planeRadius * 2;
    const geometry = new THREE.PlaneGeometry(size, size);
    const mesh = new THREE.Mesh(geometry, this.#material);
    mesh.renderOrder = 2;
    const outline = new THREE.LineSegments(new THREE.EdgesGeometry(geometry), this.#line);
    outline.renderOrder = 3;
    const group = new THREE.Group();
    group.matrixAutoUpdate = false;
    const r = state.rotation;
    const [cx, cy, cz] = state.center;
    group.matrix.set(r[0], r[3], r[6], cx, r[1], r[4], r[7], cy, r[2], r[5], r[8], cz, 0, 0, 0, 1);
    group.add(mesh, outline);
    this.#group = group;
    this.scene.add(group);
    this.container.dataset.cutPlane = JSON.stringify({
      visible: group.visible,
      center: state.center,
      rotation: state.rotation,
      rotationDegrees: state.rotationDegrees,
      planeRadius: state.planeRadius,
    });
    this.render();
  }

  dispose() {
    if (!this.#group) return;
    this.scene.remove(this.#group);
    disposeTree(this.#group);
    this.#group = null;
    this.#material.dispose();
    this.#line.dispose();
    delete this.container.dataset.cutPlane;
  }
}
