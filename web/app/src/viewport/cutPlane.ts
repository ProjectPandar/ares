import type { CutConnector, CutConnectorValidation, CutPlaneState } from "@ares-slicer/wasm";
import * as THREE from "three";
import { ConnectorLayer } from "./cutConnectorMeshes";
import { CutPlaneTool } from "./cutPlaneTool";
import { disposeTree } from "./dispose";
import { isOrthographic, worldUnitsPerPixel } from "./viewCamera";

export type Grabber = "x" | "y" | "z" | "plane";
export type Vec3 = [number, number, number];
export interface Ray {
  origin: Vec3;
  direction: Vec3;
}

export const ORCA_NEAR_PLANE = 100;

export function addVec(a: Vec3, b: Vec3): Vec3 {
  return [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
}

export function dotVec(a: Vec3, b: Vec3): number {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

export function planeNormal(state: CutPlaneState): Vec3 {
  return [state.rotation[6], state.rotation[7], state.rotation[8]];
}

export function intersectPlane(state: CutPlaneState, ray: Ray): Vec3 | null {
  const normal = planeNormal(state);
  const denominator = dotVec(normal, ray.direction);
  if (Math.abs(denominator) < 1e-12) return null;
  const delta: Vec3 = [
    state.center[0] - ray.origin[0],
    state.center[1] - ray.origin[1],
    state.center[2] - ray.origin[2],
  ];
  const t = dotVec(normal, delta) / denominator;
  return addVec(ray.origin, ray.direction.map((value) => value * t) as Vec3);
}

/** `GLGizmoCut3D`: cut quad, grabbers, connectors, cut line and selection rectangle. */
export class CutPlaneOverlay {
  #group: THREE.Group | null = null;
  #hidden = false;
  #line: THREE.Line | null = null;
  #rectangle: HTMLDivElement;
  #connectors: ConnectorLayer;
  #tool: CutPlaneTool;
  readonly #raycaster = new THREE.Raycaster();
  readonly #material: THREE.MeshBasicMaterial;
  readonly #outline: THREE.LineBasicMaterial;
  readonly #handleMaterials: THREE.MeshBasicMaterial[];
  readonly #listeners = new AbortController();

  constructor(
    private readonly scene: THREE.Scene,
    private readonly camera: THREE.PerspectiveCamera,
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
    this.#outline = new THREE.LineBasicMaterial({ color: 0x4da3ff, transparent: true, opacity: 0.9 });
    this.#handleMaterials = [0xff3c5b, 0x64c818, 0x2f88e9].map((color) => new THREE.MeshBasicMaterial({ color }));
    this.#rectangle = document.createElement("div");
    this.#rectangle.className = "cut-selection-rectangle";
    this.#rectangle.style.cssText =
      "position:fixed;pointer-events:none;border:1px solid #4da3ff;background:rgba(77,163,255,0.12);display:none;z-index:30";
    document.body.appendChild(this.#rectangle);
    this.#connectors = new ConnectorLayer(scene, camera, container);
    this.#tool = new CutPlaneTool(this, container, this.#listeners.signal);
    container.addEventListener("pointerdown", (event) => this.#tool.pointerDown(event), {
      capture: true,
      signal: this.#listeners.signal,
    });
    container.addEventListener("contextmenu", (event) => this.#tool.contextMenu(event), {
      capture: true,
      signal: this.#listeners.signal,
    });
    container.addEventListener("pointerleave", () => this.hoverConnector(null), {
      signal: this.#listeners.signal,
    });
    window.addEventListener("keydown", (event) => this.#tool.keyDown(event), {
      signal: this.#listeners.signal,
    });
  }

  set(
    state: CutPlaneState | null,
    connectors: readonly CutConnector[] = [],
    selected: readonly boolean[] = [],
    editing = false,
    validation: CutConnectorValidation | null = null,
  ) {
    // Every undo and redo ends here, also with the cut tool closed: then there is nothing to draw.
    if (!state && !this.#group) return;
    if (this.#group) {
      this.scene.remove(this.#group);
      disposeTree(this.#group);
      this.#group = null;
    }
    if (!state) {
      delete this.container.dataset.cutPlane;
      delete this.container.dataset.cutGrabbers;
      this.#connectors.set(null, [], [], false, null);
      this.render();
      return;
    }
    const size = state.planeRadius * 2;
    const geometry = new THREE.PlaneGeometry(size, size);
    const mesh = new THREE.Mesh(geometry, this.#material);
    mesh.renderOrder = 2;
    mesh.userData.grabber = "plane" satisfies Grabber;
    const outline = new THREE.LineSegments(new THREE.EdgesGeometry(geometry), this.#outline);
    outline.renderOrder = 3;
    const group = new THREE.Group();
    group.matrixAutoUpdate = false;
    const r = state.rotation;
    const [cx, cy, cz] = state.center;
    group.matrix.set(r[0], r[3], r[6], cx, r[1], r[4], r[7], cy, r[2], r[5], r[8], cz, 0, 0, 0, 1);
    group.add(mesh, outline);
    const rect = this.container.getBoundingClientRect();
    const distance = this.camera.position.distanceTo(new THREE.Vector3(cx, cy, cz));
    const worldPerPixel = isOrthographic(this.camera)
      ? worldUnitsPerPixel(this.camera, new THREE.Vector3(cx, cy, cz), rect.height)
      : (2 * Math.tan(THREE.MathUtils.degToRad(this.camera.fov / 2)) * distance) / Math.max(rect.height, 1);
    const half = Math.max(32 * worldPerPixel * 0.35, 0.05);
    const connection = state.connectionLength;
    if (!editing) {
      const connectionLine = new THREE.Line(
        new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(0, 0, 0), new THREE.Vector3(0, 0, connection)]),
        new THREE.LineBasicMaterial({ color: 0xaaaaaa }),
      );
      group.add(connectionLine);
      const addHandle = (target: Grabber, color: number, position: Vec3, shape: "sphere" | "cone") => {
        const handleGeometry =
          shape === "sphere"
            ? new THREE.SphereGeometry(half, 16, 12)
            : new THREE.ConeGeometry(0.75 * half, 1.8 * half, 16);
        const handle = new THREE.Mesh(handleGeometry, this.#handleMaterials[color]);
        handle.position.set(...position);
        handle.userData.grabber = target;
        group.add(handle);
      };
      addHandle("z", 2, [0, 0, connection], "sphere");
      addHandle("x", 0, [0, 1.25 * half, connection], "cone");
      addHandle("x", 0, [0, -1.25 * half, connection], "cone");
      addHandle("y", 1, [1.25 * half, 0, connection], "cone");
      addHandle("y", 1, [-1.25 * half, 0, connection], "cone");
    }
    group.updateMatrixWorld(true);
    group.visible = !this.#hidden;
    this.#group = group;
    this.scene.add(group);
    const screen = (local: Vec3) => {
      const point = new THREE.Vector3(...local).applyMatrix4(group.matrix).project(this.camera);
      return [(point.x * 0.5 + 0.5) * rect.width, (-point.y * 0.5 + 0.5) * rect.height];
    };
    this.container.dataset.cutPlane = JSON.stringify({
      visible: group.visible,
      center: state.center,
      rotation: state.rotation,
      rotationDegrees: state.rotationDegrees,
      planeRadius: state.planeRadius,
      connectorCount: connectors.length,
      editing,
      parts: state.parts ?? null,
    });
    this.container.dataset.cutGrabbers = JSON.stringify({
      center: screen([0, 0, 0]),
      plane: screen([0, -0.75 * state.planeRadius, 0]),
      z: screen([0, 0, connection]),
      x: screen([0, 1.25 * half, connection]),
      y: screen([1.25 * half, 0, connection]),
      normal: planeNormal(state),
      connectionLength: connection,
    });
    this.#connectors.set(state, connectors, selected, editing, validation);
    this.render();
  }

  ray(event: { clientX: number; clientY: number }): Ray {
    const rect = this.container.getBoundingClientRect();
    const ndc = new THREE.Vector2(
      ((event.clientX - rect.left) / Math.max(rect.width, 1)) * 2 - 1,
      -((event.clientY - rect.top) / Math.max(rect.height, 1)) * 2 + 1,
    );
    this.#raycaster.setFromCamera(ndc, this.camera);
    const origin = this.#raycaster.ray.origin.toArray() as Vec3;
    const direction = this.#raycaster.ray.direction.clone().normalize().toArray() as Vec3;
    return { origin, direction };
  }

  linePoint(ray: Ray): Vec3 {
    const forward = new THREE.Vector3();
    this.camera.getWorldDirection(forward);
    const along = forward.x * ray.direction[0] + forward.y * ray.direction[1] + forward.z * ray.direction[2];
    const distance = ORCA_NEAR_PLANE / Math.max(along, 1e-6);
    return addVec(ray.origin, ray.direction.map((value) => value * distance) as Vec3);
  }

  hitGrabber(ray: Ray): Grabber | null {
    if (!this.#group) return null;
    this.#group.updateMatrixWorld(true);
    this.#raycaster.set(new THREE.Vector3(...ray.origin), new THREE.Vector3(...ray.direction));
    for (const hit of this.#raycaster.intersectObject(this.#group, true)) {
      const grabber = hit.object.userData.grabber as Grabber | undefined;
      if (grabber) return grabber;
    }
    return null;
  }

  hitConnector(ray: Ray): number | null {
    this.#raycaster.set(new THREE.Vector3(...ray.origin), new THREE.Vector3(...ray.direction));
    return this.#connectors.hit(this.#raycaster);
  }

  connectorScreen(index: number): [number, number] | null {
    return this.#connectors.screen(index);
  }

  hoverConnector(index: number | null) {
    this.#connectors.setHovered(index);
  }

  setHidden(hidden: boolean) {
    this.#hidden = hidden;
    if (this.#group) this.#group.visible = !hidden;
    this.render();
  }

  showCutLine(begin: Vec3 | null, end: Vec3 | null) {
    if (this.#line) {
      this.scene.remove(this.#line);
      disposeTree(this.#line);
      this.#line = null;
    }
    if (!begin || !end) {
      this.render();
      return;
    }
    const line = new THREE.Line(
      new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(...begin), new THREE.Vector3(...end)]),
      new THREE.LineBasicMaterial({ color: 0xffc400, depthTest: false }),
    );
    line.renderOrder = 4;
    this.#line = line;
    this.scene.add(line);
    this.render();
  }

  showRectangle(rect: { x0: number; y0: number; x1: number; y1: number } | null) {
    if (!rect) {
      this.#rectangle.style.display = "none";
      return;
    }
    const bounds = this.container.getBoundingClientRect();
    const left = Math.min(rect.x0, rect.x1) + bounds.left;
    const top = Math.min(rect.y0, rect.y1) + bounds.top;
    this.#rectangle.style.display = "block";
    this.#rectangle.style.left = `${left}px`;
    this.#rectangle.style.top = `${top}px`;
    this.#rectangle.style.width = `${Math.abs(rect.x1 - rect.x0)}px`;
    this.#rectangle.style.height = `${Math.abs(rect.y1 - rect.y0)}px`;
  }

  draw() {
    this.render();
  }

  dispose() {
    this.#listeners.abort();
    this.#tool.dispose();
    this.showCutLine(null, null);
    this.showRectangle(null);
    this.#rectangle.remove();
    this.#connectors.dispose();
    if (this.#group) {
      this.scene.remove(this.#group);
      disposeTree(this.#group);
      this.#group = null;
    }
    this.#material.dispose();
    this.#outline.dispose();
    for (const material of this.#handleMaterials) material.dispose();
    delete this.container.dataset.cutPlane;
    delete this.container.dataset.cutGrabbers;
    delete this.container.dataset.cutConnectors;
  }
}
