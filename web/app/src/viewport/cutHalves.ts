import type { CutHalf } from "@ares-slicer/wasm";
import * as THREE from "three";
import { gouraudLightMaterial, type Rgba } from "./gouraud";

const UPPER: Rgba = [0, 1, 1, 1];
const LOWER: Rgba = [1, 0, 1, 1];
const MODIFIER: Rgba = [0.75, 0.75, 0.75, 0.5];

/** `PartSelection::render` (`GLGizmoCut.cpp:2204-2240`): the halves of the open Dovetail cut. */
export class CutHalvesView {
  readonly #group = new THREE.Group();
  readonly #scene: THREE.Scene;

  constructor(scene: THREE.Scene) {
    this.#scene = scene;
    scene.add(this.#group);
  }

  get shown() {
    return this.#group.children.length > 0;
  }

  set(halves: readonly CutHalf[]) {
    for (const mesh of [...this.#group.children] as THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>[]) {
      this.#group.remove(mesh);
      mesh.geometry.dispose();
      mesh.material.dispose();
    }
    for (const { upper, modelPart, positions } of halves) {
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
      geometry.computeVertexNormals();
      const material = gouraudLightMaterial(modelPart ? (upper ? UPPER : LOWER) : MODIFIER);
      material.uniforms.emissionFactor.value = 0;
      if (!modelPart) {
        material.transparent = true;
        material.blending = THREE.NormalBlending;
      }
      this.#group.add(new THREE.Mesh(geometry, material));
    }
  }

  dispose() {
    this.set([]);
    this.#scene.remove(this.#group);
  }
}
