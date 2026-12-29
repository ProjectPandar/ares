import * as THREE from "three";
import type { ModelMaterials } from "./models";
import { type SectionPlaneData, sectionPointVisible } from "./sectionViewState";

export interface SectionCapMesh {
  positions: Float32Array;
  matrix: number[];
  color: string;
}

/** Applies the section plane to model materials, keeps section caps and answers the picking test. */
export class ViewportSection {
  readonly #caps = new THREE.Group();
  readonly #renderer: THREE.WebGLRenderer;
  readonly #materials: ModelMaterials;
  readonly #camera: THREE.PerspectiveCamera;
  readonly #models: THREE.Object3D;
  #plane: THREE.Plane | null = null;
  #data: SectionPlaneData | null = null;
  #onWheel?: (delta: number) => void;

  constructor(
    renderer: THREE.WebGLRenderer,
    camera: THREE.PerspectiveCamera,
    scene: THREE.Scene,
    materials: ModelMaterials,
    models: THREE.Object3D,
  ) {
    this.#renderer = renderer;
    this.#camera = camera;
    this.#materials = materials;
    this.#models = models;
    this.#caps.name = "section-caps";
    scene.add(this.#caps);
  }

  setWheelHandler(handler: ((delta: number) => void) | undefined) {
    this.#onWheel = handler;
  }

  wheel(delta: number) {
    this.#onWheel?.(delta);
  }

  setPlane(plane: SectionPlaneData | null) {
    this.#data = plane;
    const clipped = plane
      ? new THREE.Plane(new THREE.Vector3(-plane.normal[0], -plane.normal[1], -plane.normal[2]), plane.offset)
      : null;
    this.#plane = clipped;
    this.#renderer.localClippingEnabled = clipped !== null;
    this.#renderer.clippingPlanes = clipped ? [clipped] : [];
    this.#materials.setClippingPlane(clipped);
  }

  visible(point: THREE.Vector3): boolean {
    return sectionPointVisible(this.#data, [point.x, point.y, point.z]);
  }

  bounds(): { center: [number, number, number]; radius: number } | null {
    const box = new THREE.Box3().setFromObject(this.#models);
    if (box.isEmpty()) return null;
    const sphere = box.getBoundingSphere(new THREE.Sphere());
    return { center: [sphere.center.x, sphere.center.y, sphere.center.z], radius: sphere.radius };
  }

  plane(): THREE.Plane | null {
    return this.#plane;
  }

  cameraForward(): [number, number, number] {
    const direction = new THREE.Vector3();
    this.#camera.getWorldDirection(direction);
    return [direction.x, direction.y, direction.z];
  }

  setCaps(caps: readonly SectionCapMesh[]) {
    for (const child of [...this.#caps.children]) {
      this.#caps.remove(child);
      if (child instanceof THREE.Mesh) {
        child.geometry.dispose();
        (child.material as THREE.Material).dispose();
      }
    }
    for (const cap of caps) {
      if (cap.positions.length < 9) continue;
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute("position", new THREE.BufferAttribute(cap.positions, 3));
      const material = new THREE.MeshBasicMaterial({
        color: new THREE.Color(cap.color),
        side: THREE.DoubleSide,
        polygonOffset: true,
        polygonOffsetFactor: -1,
        polygonOffsetUnits: -1,
      });
      const mesh = new THREE.Mesh(geometry, material);
      mesh.matrixAutoUpdate = false;
      mesh.matrix.fromArray(cap.matrix);
      this.#caps.add(mesh);
    }
  }

  dispose() {
    this.setCaps([]);
    this.setPlane(null);
  }
}
