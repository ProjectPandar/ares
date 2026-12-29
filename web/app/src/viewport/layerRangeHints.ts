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

  /**
   * `Selection::render_sidebar_layers_hints` (Selection.cpp:2931-2999): the Min plane and the
   * Max plane keep their colours from either side; only the draw order depends on the camera
   * (above: Min first, below: Max first).
   */
  refresh() {
    if (!this.#hint || !this.#meshes) return;
    // Camera::get_dir_forward().dot(Vec3d::UnitZ()) < 0.0.
    const cameraOnTop = this.#camera.z < 0;
    const [min, max] = this.#meshes;
    const paint = (mesh: PlaneMesh, solid: boolean) => {
      mesh.material.color.copy(solid ? SOLID : TRANSPARENT);
      mesh.material.opacity = solid ? 1 : 0.5;
      mesh.material.transparent = !solid;
      mesh.material.depthWrite = solid;
    };
    paint(min, this.#hint.type === "min");
    paint(max, this.#hint.type === "max");
    min.renderOrder = cameraOnTop ? 0 : 1;
    max.renderOrder = cameraOnTop ? 1 : 0;
  }

  /** The two hint planes by height and draw order, for the GL-free unit test. */
  planes() {
    if (!this.#hint || !this.#meshes) return [];
    return [this.#hint.min, this.#hint.max].map((z, index) => {
      const mesh = this.#meshes![index];
      return {
        z,
        color: mesh.material.color.toArray(),
        opacity: mesh.material.opacity,
        transparent: mesh.material.transparent,
        depthWrite: mesh.material.depthWrite,
        renderOrder: mesh.renderOrder,
      };
    });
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
