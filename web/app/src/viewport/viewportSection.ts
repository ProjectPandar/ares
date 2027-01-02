import * as THREE from "three";
import type { ModelMaterials } from "./models";
import type { ViewportToolpaths } from "./viewportToolpaths";
import { type SectionPlaneData, sectionPointVisible } from "./sectionViewState";

export type SectionCapMesh = Float32Array;

/** Applies the section plane to model and toolpath materials, keeps caps and answers picking. */
export class ViewportSection {
  readonly #caps = new THREE.Group();
  readonly #renderer: THREE.WebGLRenderer;
  readonly #materials: ModelMaterials;
  readonly #toolpaths: ViewportToolpaths;
  readonly #camera: THREE.PerspectiveCamera;
  #data: SectionPlaneData | null = null;
  #onWheel?: (delta: number) => void;
  #onPlane?: (plane: SectionPlaneData | null) => void;

  constructor(
    renderer: THREE.WebGLRenderer,
    camera: THREE.PerspectiveCamera,
    scene: THREE.Scene,
    materials: ModelMaterials,
    toolpaths: ViewportToolpaths,
  ) {
    this.#renderer = renderer;
    this.#camera = camera;
    this.#materials = materials;
    this.#toolpaths = toolpaths;
    this.#caps.name = "section-caps";
    scene.add(this.#caps);
  }

  setWheelHandler(handler: ((delta: number) => void) | undefined) {
    this.#onWheel = handler;
  }

  wheel(delta: number) {
    this.#onWheel?.(delta);
  }

  setPlaneListener(listener: ((plane: SectionPlaneData | null) => void) | undefined) {
    this.#onPlane = listener;
  }

  setPlane(plane: SectionPlaneData | null) {
    this.#data = plane;
    const clipped = plane
      ? new THREE.Plane(new THREE.Vector3(-plane.normal[0], -plane.normal[1], -plane.normal[2]), plane.offset)
      : null;
    this.#renderer.localClippingEnabled = clipped !== null;
    this.#materials.setClippingPlane(clipped);
    this.#toolpaths.setClippingPlane(plane);
    this.#onPlane?.(plane);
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
    for (const child of [...this.#caps.children]) {
      this.#caps.remove(child);
      if (child instanceof THREE.Mesh) {
        child.geometry.dispose();
        (child.material as THREE.Material).dispose();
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
  }

  dispose() {
    this.setCaps(null);
    this.setPlane(null);
  }
}
