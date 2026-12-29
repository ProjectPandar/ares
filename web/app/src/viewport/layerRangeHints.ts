import * as THREE from "three";

/** `Selection::render_sidebar_layers_hints` (Selection.cpp:2905-3004). */
export interface LayerRangeHint {
  min: number;
  max: number;
  type: "min" | "max" | "none";
}

const SOLID = new THREE.Color(0, 174 / 255, 66 / 255);
const TRANSPARENT = new THREE.Color(0.8, 0.8, 0.8);

type PlaneMesh = THREE.Mesh<THREE.BufferGeometry, THREE.MeshBasicMaterial>;

function plane(geometry: THREE.BufferGeometry, solid: boolean): PlaneMesh {
  const material = new THREE.MeshBasicMaterial({
    color: solid ? SOLID : TRANSPARENT,
    opacity: solid ? 1 : 0.5,
    transparent: !solid,
    depthWrite: solid,
    side: THREE.DoubleSide,
  });
  const mesh = new THREE.Mesh(geometry, material);
  mesh.matrixAutoUpdate = false;
  mesh.frustumCulled = false;
  return mesh;
}

/** The two transparent/solid planes around the selection box while a range bound is edited. */
export class LayerRangeHints {
  readonly #group = new THREE.Group();
  readonly #camera = new THREE.Vector3();
  #hint: LayerRangeHint | null = null;
  #box: THREE.Box3 | null = null;
  #meshes: [PlaneMesh, PlaneMesh] | null = null;

  constructor(scene: THREE.Scene) {
    scene.add(this.#group);
  }

  setFromModels(
    hint: LayerRangeHint | null,
    models: readonly THREE.Object3D[],
    objectId: number | null,
    instance: number | null,
  ) {
    if (!hint || objectId === null) {
      this.set(null, null);
      return;
    }
    const box = new THREE.Box3();
    for (const group of models) {
      if (group.userData.objectId !== objectId) continue;
      if (instance !== null && group.userData.ref.instance !== instance) continue;
      box.union(new THREE.Box3().setFromObject(group));
    }
    this.set(hint, box.isEmpty() ? null : box);
  }

  set(hint: LayerRangeHint | null, box: THREE.Box3 | null) {
    this.#hint = hint;
    this.#box = box && !box.isEmpty() ? box.clone() : null;
    this.#clear();
    if (!this.#hint || !this.#box) return;
    const min = this.#hint.min;
    const max = this.#hint.max;
    const p1x = this.#box.min.x - 10;
    const p1y = this.#box.min.y - 10;
    const p2x = this.#box.max.x + 10;
    const p2y = this.#box.max.y + 10;
    const geometry = (z: number) => {
      const shape = new THREE.BufferGeometry();
      shape.setAttribute(
        "position",
        new THREE.Float32BufferAttribute([p1x, p1y, z, p2x, p1y, z, p2x, p2y, z, p1x, p2y, z], 3),
      );
      shape.setIndex([0, 1, 2, 2, 3, 0]);
      return shape;
    };
    this.#meshes = [plane(geometry(min), false), plane(geometry(max), false)];
    this.#group.add(this.#meshes[0], this.#meshes[1]);
    this.refresh();
  }

  /** Camera-dependent colour and draw order (`is_looking_downward`, `type`). */
  refresh() {
    if (!this.#hint || !this.#meshes) return;
    // Camera::get_dir_forward().dot(Vec3d::UnitZ()) < 0.0.
    const cameraOnTop = this.#camera.z < 0;
    const [first, second] = this.#meshes;
    const solidFirst = (cameraOnTop && this.#hint.type === "min") || (!cameraOnTop && this.#hint.type === "max");
    const solidSecond = (cameraOnTop && this.#hint.type === "max") || (!cameraOnTop && this.#hint.type === "min");
    first.material.color.copy(solidFirst ? SOLID : TRANSPARENT);
    first.material.opacity = solidFirst ? 1 : 0.5;
    first.material.transparent = !solidFirst;
    first.material.depthWrite = solidFirst;
    second.material.color.copy(solidSecond ? SOLID : TRANSPARENT);
    second.material.opacity = solidSecond ? 1 : 0.5;
    second.material.transparent = !solidSecond;
    second.material.depthWrite = solidSecond;
    // z1 is the far plane and z2 the near plane (min/max swapped when the camera is below).
    first.renderOrder = 0;
    second.renderOrder = 1;
  }

  /** Reads the camera forward direction before refreshing the camera-dependent state. */
  updateCamera(camera: THREE.PerspectiveCamera) {
    camera.getWorldDirection(this.#camera);
    this.refresh();
  }

  #clear() {
    for (const mesh of this.#meshes ?? []) {
      this.#group.remove(mesh);
      mesh.geometry.dispose();
      (mesh.material as THREE.Material).dispose();
    }
    this.#meshes = null;
  }

  dispose() {
    this.#clear();
    this.#group.removeFromParent();
  }
}
