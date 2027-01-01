import * as THREE from "three";
import type { ModelMaterials } from "./models";
import { type SectionPlaneData, sectionPointVisible } from "./sectionViewState";

export type SectionCapMesh = Float32Array;

/** Applies the section plane to model materials, keeps section caps and answers the picking test. */
export class ViewportSection {
  readonly #caps = new THREE.Group();
  readonly #contour = new THREE.Group();
  readonly #renderer: THREE.WebGLRenderer;
  readonly #materials: ModelMaterials;
  readonly #camera: THREE.PerspectiveCamera;
  #data: SectionPlaneData | null = null;
  #onWheel?: (delta: number) => void;

  constructor(
    renderer: THREE.WebGLRenderer,
    camera: THREE.PerspectiveCamera,
    scene: THREE.Scene,
    materials: ModelMaterials,
  ) {
    this.#renderer = renderer;
    this.#camera = camera;
    this.#materials = materials;
    this.#caps.name = "section-caps";
    this.#contour.name = "section-contour";
    scene.add(this.#caps, this.#contour);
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
    this.#renderer.localClippingEnabled = clipped !== null;
    this.#materials.setClippingPlane(clipped);
  }

  visible(point: THREE.Vector3): boolean {
    return sectionPointVisible(this.#data, [point.x, point.y, point.z]);
  }

  cameraForward(): [number, number, number] {
    const direction = new THREE.Vector3();
    this.#camera.getWorldDirection(direction);
    return [direction.x, direction.y, direction.z];
  }

  setCaps(positions: Float32Array | null) {
    for (const group of [this.#caps, this.#contour]) {
      for (const child of [...group.children]) {
        group.remove(child);
        if (child instanceof THREE.Mesh || child instanceof THREE.LineSegments) {
          child.geometry.dispose();
          (child.material as THREE.Material).dispose();
        }
      }
    }
    if (!positions || positions.length < 9) return;
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute("position", new THREE.BufferAttribute(positions, 3));
    const material = new THREE.MeshBasicMaterial({
      color: new THREE.Color().setRGB(0.25, 0.25, 0.25, THREE.SRGBColorSpace),
      side: THREE.DoubleSide,
      polygonOffset: true,
      polygonOffsetFactor: -1,
      polygonOffsetUnits: -1,
    });
    const mesh = new THREE.Mesh(geometry, material);
    mesh.matrixAutoUpdate = false;
    this.#caps.add(mesh);
    const contour = new THREE.LineSegments(
      new THREE.EdgesGeometry(geometry, 1),
      new THREE.LineBasicMaterial({ color: 0xffffff, linewidth: 0.4 }),
    );
    contour.matrixAutoUpdate = false;
    this.#contour.add(contour);
  }

  dispose() {
    this.setCaps(null);
    this.setPlane(null);
  }
}
