import type { BrimEarsView } from "@ares-slicer/wasm";
import * as THREE from "three";

const COLORS = {
  default: new THREE.Color(0.7, 0.7, 0.7),
  selected: new THREE.Color(0, 0.5, 0.5),
  error: new THREE.Color(1, 0.3, 0.3),
  hover: new THREE.Color(0, 1, 1),
  preview: new THREE.Color(0.7, 0.7, 0.7),
};

const UNIT_CYLINDER = new THREE.CylinderGeometry(1, 1, 1, 16);
UNIT_CYLINDER.rotateX(Math.PI / 2);
const Z_AXIS = new THREE.Vector3(0, 0, 1);

export type SelectionRectangle = {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
  deselect: boolean;
};
export type PublishedDrag = { index: number } | null;

/** The 3D ear marks, hover mark, selection rectangle and the canvas's `data-brim-ears` probe. */
export class BrimEarsOverlay {
  readonly group = new THREE.Group();
  readonly #scene: THREE.Scene;
  readonly #camera: THREE.PerspectiveCamera;
  readonly #models: THREE.Group;
  readonly #container: HTMLElement;
  readonly #render: () => void;
  readonly #selection: HTMLDivElement;
  #view: BrimEarsView | null = null;
  #meshes: THREE.Mesh[] = [];
  #materials: THREE.MeshBasicMaterial[] = [];
  #preview: THREE.Mesh | null = null;
  #previewMaterial: THREE.MeshBasicMaterial | null = null;
  #hovered: number | null = null;
  #previewPoint: [number, number, number] | null = null;
  #rectangle: SelectionRectangle | null = null;
  #drag: PublishedDrag = null;

  constructor(
    scene: THREE.Scene,
    camera: THREE.PerspectiveCamera,
    models: THREE.Group,
    container: HTMLElement,
    render: () => void,
  ) {
    this.#scene = scene;
    this.#camera = camera;
    this.#models = models;
    this.#container = container;
    this.#render = render;
    this.group.matrixAutoUpdate = false;
    this.group.visible = false;
    this.#scene.add(this.group);
    this.#selection = document.createElement("div");
    this.#selection.className = "brim-ears-selection";
    this.#selection.hidden = true;
    container.appendChild(this.#selection);
  }

  get view() {
    return this.#view;
  }

  setView(view: BrimEarsView | null) {
    if (view && this.#view && (view.objectId !== this.#view.objectId || view.instance !== this.#view.instance)) {
      this.#hovered = null;
      this.#previewPoint = null;
    }
    this.#view = view;
    if (view && this.#hovered !== null && this.#hovered >= view.entries.length) this.#hovered = null;
    this.#rebuild();
  }

  refresh() {
    this.#rebuild();
  }

  setHover(hovered: number | null, preview: [number, number, number] | null) {
    const changed =
      hovered !== this.#hovered ||
      preview?.[0] !== this.#previewPoint?.[0] ||
      preview?.[1] !== this.#previewPoint?.[1] ||
      preview?.[2] !== this.#previewPoint?.[2];
    this.#hovered = hovered;
    this.#previewPoint = preview;
    if (changed) this.#appearance();
  }

  setDrag(drag: PublishedDrag) {
    this.#drag = drag;
    this.#publish();
  }

  setRectangle(rectangle: SelectionRectangle | null) {
    this.#rectangle = rectangle;
    if (!rectangle) {
      this.#selection.hidden = true;
      this.#publish();
      return;
    }
    const bounds = this.#container.getBoundingClientRect();
    this.#selection.hidden = false;
    this.#selection.style.left = `${Math.min(rectangle.x0, rectangle.x1) - bounds.left}px`;
    this.#selection.style.top = `${Math.min(rectangle.y0, rectangle.y1) - bounds.top}px`;
    this.#selection.style.width = `${Math.abs(rectangle.x1 - rectangle.x0)}px`;
    this.#selection.style.height = `${Math.abs(rectangle.y1 - rectangle.y0)}px`;
    this.#publish();
  }

  dispose() {
    this.#clearMeshes();
    this.#scene.remove(this.group);
    this.#selection.remove();
  }

  #instanceGroup(): THREE.Object3D | undefined {
    const view = this.#view;
    if (!view) return undefined;
    return this.#models.children.find(
      (node) => node.userData.objectId === view.objectId && node.userData.ref.instance === view.instance,
    );
  }

  #clearMeshes() {
    for (const mesh of this.#meshes) this.group.remove(mesh);
    for (const material of this.#materials) material.dispose();
    this.#meshes = [];
    this.#materials = [];
    if (this.#preview) {
      this.group.remove(this.#preview);
      this.#previewMaterial?.dispose();
      this.#preview = null;
      this.#previewMaterial = null;
    }
  }

  #rebuild() {
    this.#clearMeshes();
    const view = this.#view;
    const instance = this.#instanceGroup();
    const active = !!view && !!instance;
    this.group.visible = active;
    this.#selection.hidden = !active || !this.#rectangle;
    if (!view || !instance) {
      this.#publish();
      return;
    }
    this.group.matrix.copy(instance.matrixWorld);
    this.group.updateMatrixWorld(true);
    this.#meshes = view.entries.map((entry, index) => {
      const material = new THREE.MeshBasicMaterial({
        color: COLORS.default,
        transparent: true,
        depthWrite: false,
        depthTest: true,
      });
      this.#materials.push(material);
      const mesh = new THREE.Mesh(UNIT_CYLINDER, material);
      mesh.position.fromArray(entry.position);
      mesh.quaternion.setFromUnitVectors(Z_AXIS, new THREE.Vector3(...entry.normal).normalize());
      mesh.scale.set(entry.headFrontRadius, entry.headFrontRadius, 0.2);
      mesh.renderOrder = 2;
      mesh.userData.entryIndex = index;
      this.group.add(mesh);
      return mesh;
    });
    this.#appearance();
  }

  #appearance() {
    const view = this.#view;
    if (!view) return;
    view.entries.forEach((entry, index) => {
      const material = this.#materials[index];
      if (!material) return;
      if (this.#hovered === index) {
        material.color.copy(COLORS.hover);
        material.opacity = 1;
      } else if (entry.selected) {
        material.color.copy(COLORS.selected);
        material.opacity = 1;
      } else if (entry.isError) {
        material.color.copy(COLORS.error);
        material.opacity = 0.5;
      } else {
        material.color.copy(COLORS.default);
        material.opacity = 1;
      }
    });
    if (this.#previewPoint) {
      if (!this.#preview) {
        this.#previewMaterial = new THREE.MeshBasicMaterial({
          color: COLORS.preview,
          transparent: true,
          opacity: 0.5,
          depthWrite: false,
        });
        this.#preview = new THREE.Mesh(UNIT_CYLINDER, this.#previewMaterial);
        this.#preview.renderOrder = 3;
        this.group.add(this.#preview);
      }
      this.#preview.visible = true;
      this.#preview.position.fromArray(this.#previewPoint);
      this.#preview.scale.set(view.newPointHeadRadius, view.newPointHeadRadius, 0.2);
    } else if (this.#preview) {
      this.#preview.visible = false;
    }
    this.#publish();
    this.#render();
  }

  #publish() {
    const view = this.#view;
    if (!view) {
      delete this.#container.dataset.brimEars;
      return;
    }
    const instance = this.#instanceGroup();
    const bounds = this.#container.getBoundingClientRect();
    const entries = instance
      ? view.entries.map((entry) => this.screen(new THREE.Vector3(...entry.position), instance, bounds))
      : [];
    const preview =
      instance && this.#previewPoint ? this.screen(new THREE.Vector3(...this.#previewPoint), instance, bounds) : null;
    const rect = this.#rectangle;
    const rectangle = rect
      ? {
          x0: Math.min(rect.x0, rect.x1) - bounds.left,
          y0: Math.min(rect.y0, rect.y1) - bounds.top,
          x1: Math.max(rect.x0, rect.x1) - bounds.left,
          y1: Math.max(rect.y0, rect.y1) - bounds.top,
        }
      : null;
    this.#container.dataset.brimEars = JSON.stringify({
      entries,
      visible: instance ? view.entries.map((_, index) => this.#visible(instance, index)) : [],
      selected: view.entries.map((entry) => entry.selected),
      errors: view.entries.map((entry) => entry.isError),
      radii: view.entries.map((entry) => entry.headFrontRadius),
      newRadius: view.newPointHeadRadius,
      maxAngle: view.maxAngle,
      detectionRadius: view.detectionRadius,
      detectionRadiusMax: view.detectionRadiusMax,
      selectionEmpty: view.selectionEmpty,
      invalidCount: view.invalidCount,
      brimNotPainted: view.brimNotPainted,
      hover: this.#hovered,
      preview,
      drag: this.#drag ? this.#drag.index : null,
      rectangle,
    });
  }

  screen(local: THREE.Vector3, instance: THREE.Object3D, bounds: DOMRect): [number, number] {
    instance.updateWorldMatrix(true, false);
    const world = local.clone().applyMatrix4(instance.matrixWorld).project(this.#camera);
    return [Math.round(((world.x + 1) / 2) * bounds.width), Math.round(((1 - world.y) / 2) * bounds.height)];
  }

  hitEntry(ray: THREE.Raycaster): number | null {
    const instance = this.#instanceGroup();
    if (!instance || !this.group.visible) return null;
    this.group.matrix.copy(instance.matrixWorld);
    this.group.updateMatrixWorld(true);
    const hit = ray.intersectObjects(this.#meshes, false)[0];
    return hit ? (hit.object.userData.entryIndex as number) : null;
  }

  hitModel(ray: THREE.Raycaster): [number, number, number] | null {
    const instance = this.#instanceGroup();
    if (!instance) return null;
    const hit = ray
      .intersectObject(instance, true)
      .find(
        (candidate) => candidate.object instanceof THREE.Mesh && candidate.object.userData.volumeType === "ModelPart",
      );
    if (!hit) return null;
    const local = hit.point.clone().applyMatrix4(instance.matrixWorld.clone().invert());
    return [local.x, local.y, local.z];
  }

  #unobscured(instance: THREE.Object3D, local: THREE.Vector3): boolean {
    const parts: THREE.Mesh[] = [];
    instance.traverse((node) => {
      if (node instanceof THREE.Mesh && node.userData.volumeType === "ModelPart") parts.push(node);
    });
    if (parts.length === 0) return true;
    const world = local.clone().applyMatrix4(instance.matrixWorld);
    this.#camera.updateMatrixWorld();
    const toward = this.#camera.position.clone().sub(world);
    const distance = toward.length();
    if (distance === 0) return true;
    const direction = toward.divideScalar(distance);
    const origin = world.clone().addScaledVector(direction, 1e-4);
    const raycaster = new THREE.Raycaster(origin, direction, 0, distance);
    return raycaster.intersectObjects(parts, false).length === 0;
  }

  #visible(instance: THREE.Object3D, index: number): boolean {
    const entry = this.#view?.entries[index];
    if (!entry) return false;
    const position = new THREE.Vector3(...entry.position);
    if (this.#unobscured(instance, position)) return true;
    return this.#unobscured(instance, position.clone().add(new THREE.Vector3(...entry.normal)));
  }

  insideRectangle(rectangle: SelectionRectangle, index: number): boolean {
    const instance = this.#instanceGroup();
    const view = this.#view;
    if (!instance || !view) return false;
    instance.updateWorldMatrix(true, true);
    const bounds = this.#container.getBoundingClientRect();
    const [x, y] = this.screen(new THREE.Vector3(...view.entries[index].position), instance, bounds);
    const left = Math.min(rectangle.x0, rectangle.x1) - bounds.left;
    const right = Math.max(rectangle.x0, rectangle.x1) - bounds.left;
    const top = Math.min(rectangle.y0, rectangle.y1) - bounds.top;
    const bottom = Math.max(rectangle.y0, rectangle.y1) - bounds.top;
    return x >= left && x <= right && y >= top && y <= bottom && this.#visible(instance, index);
  }

  bounds(): DOMRect {
    return this.#container.getBoundingClientRect();
  }
}
