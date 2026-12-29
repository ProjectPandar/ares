import type { CutConnector, CutPlaneState } from "@ares-slicer/wasm";
import * as THREE from "three";
import { useCutPlane } from "../state/cutPlane";
import { disposeTree } from "./dispose";

type Grabber = "x" | "y" | "z" | "plane";
type Vec3 = [number, number, number];

interface Drag {
  kind: "move" | "rotate" | "line";
  grabber?: Grabber;
  startRotation?: [number, number, number, number, number, number, number, number, number];
  startPoint?: Vec3;
  initialCenter?: Vec3;
  begin?: Vec3;
  end?: Vec3;
  rayDirection?: Vec3;
  lastRay?: { origin: Vec3; direction: Vec3 };
  snapshot?: boolean;
  moved: boolean;
}

const AXIS_COLORS = [0xff3c5b, 0x64c818, 0x2f88e9];

function add(a: Vec3, b: Vec3): Vec3 {
  return [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
}

function dot(a: Vec3, b: Vec3): number {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

function normalOf(state: CutPlaneState): Vec3 {
  return [state.rotation[6], state.rotation[7], state.rotation[8]];
}

/** `GLGizmoCut3D`: the cut quad, X/Y rotation cones, Z sphere, and Shift cut line. */
export class CutPlaneOverlay {
  #group: THREE.Group | null = null;
  #line: THREE.Line | null = null;
  #drag: Drag | null = null;
  #queue: Promise<void> = Promise.resolve();
  #disposeGeometry: THREE.BufferGeometry | null = null;
  readonly #material: THREE.MeshBasicMaterial;
  readonly #outline: THREE.LineBasicMaterial;
  readonly #handleMaterials: THREE.MeshBasicMaterial[];
  readonly #raycaster = new THREE.Raycaster();
  readonly #listeners = new AbortController();
  #gesture = new AbortController();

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
    this.#handleMaterials = AXIS_COLORS.map((color) => new THREE.MeshBasicMaterial({ color }));
    const { signal } = this.#listeners;
    container.addEventListener("pointerdown", (event) => this.#down(event), { capture: true, signal });
  }

  set(state: CutPlaneState | null, connectors: readonly CutConnector[] = []) {
    if (this.#group) {
      this.scene.remove(this.#group);
      disposeTree(this.#group);
      this.#group = null;
    }
    this.#disposeGeometry?.dispose();
    this.#disposeGeometry = null;
    if (!state) {
      delete this.container.dataset.cutPlane;
      delete this.container.dataset.cutGrabbers;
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
    const worldPerPixel =
      (2 * Math.tan(THREE.MathUtils.degToRad(this.camera.fov / 2)) * distance) / Math.max(rect.height, 1);
    const half = Math.max(32 * worldPerPixel * 0.35, 0.05);
    const connection = state.connectionLength;
    const connectionLine = new THREE.Line(
      new THREE.BufferGeometry().setFromPoints([new THREE.Vector3(0, 0, 0), new THREE.Vector3(0, 0, connection)]),
      new THREE.LineBasicMaterial({ color: 0xaaaaaa }),
    );
    group.add(connectionLine);
    const addHandle = (target: Grabber, color: number, position: Vec3, shape: "sphere" | "cone", rotate?: Vec3) => {
      const handleGeometry =
        shape === "sphere"
          ? new THREE.SphereGeometry(half, 16, 12)
          : new THREE.ConeGeometry(0.75 * half, 1.8 * half, 16);
      const handle = new THREE.Mesh(handleGeometry, this.#handleMaterials[color]);
      handle.position.set(...position);
      if (rotate) handle.rotation.set(...rotate);
      handle.userData.grabber = target;
      group.add(handle);
    };
    addHandle("z", 2, [0, 0, connection], "sphere");
    const xOffsets: Vec3[] = [
      [0, 1.25 * half, connection],
      [0, -1.25 * half, connection],
    ];
    for (const offset of xOffsets) addHandle("x", 0, offset, "cone");
    const yOffsets: Vec3[] = [
      [1.25 * half, 0, connection],
      [-1.25 * half, 0, connection],
    ];
    for (const offset of yOffsets) addHandle("y", 1, offset, "cone", [0, 0, 0]);
    group.updateMatrixWorld(true);
    this.#group = group;
    this.#disposeGeometry = geometry;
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
    });
    this.container.dataset.cutGrabbers = JSON.stringify({
      center: screen([0, 0, 0]),
      plane: screen([0, -0.75 * state.planeRadius, 0]),
      z: screen([0, 0, connection]),
      x: screen([0, 1.25 * half, connection]),
      y: screen([1.25 * half, 0, connection]),
      normal: normalOf(state),
      connectionLength: connection,
    });
    this.render();
  }

  #ray(event: PointerEvent) {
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

  #hit(origin: Vec3, direction: Vec3): Grabber | null {
    if (!this.#group) return null;
    this.#group.updateMatrixWorld(true);
    this.#raycaster.set(new THREE.Vector3(...origin), new THREE.Vector3(...direction));
    for (const hit of this.#raycaster.intersectObject(this.#group, true)) {
      const grabber = hit.object.userData.grabber as Grabber | undefined;
      if (grabber) return grabber;
    }
    return null;
  }

  #linePoint(ray: { origin: Vec3; direction: Vec3 }): Vec3 {
    const forward = new THREE.Vector3();
    this.camera.getWorldDirection(forward);
    const along = forward.x * ray.direction[0] + forward.y * ray.direction[1] + forward.z * ray.direction[2];
    const distance = 100 / Math.max(along, 1e-6);
    return add(ray.origin, ray.direction.map((value) => value * distance) as Vec3);
  }

  #intersect(state: CutPlaneState, ray: { origin: Vec3; direction: Vec3 }): Vec3 | null {
    const normal = normalOf(state);
    const denominator = dot(normal, ray.direction);
    if (Math.abs(denominator) < 1e-12) return null;
    const t =
      dot(normal, [state.center[0] - ray.origin[0], state.center[1] - ray.origin[1], state.center[2] - ray.origin[2]]) /
      denominator;
    return add(ray.origin, ray.direction.map((value) => value * t) as Vec3);
  }

  #intercept(event: PointerEvent) {
    event.preventDefault();
    event.stopImmediatePropagation();
  }

  #down(event: PointerEvent) {
    const state = useCutPlane.getState().state;
    if (!state || event.button !== 0 || this.#drag) return;
    const ray = this.#ray(event);
    if (event.shiftKey) {
      const point = add(this.#linePoint(ray), ray.direction);
      this.#drag = { kind: "line", begin: point, end: point, rayDirection: ray.direction, lastRay: ray, moved: false };
      this.#showCutLine(point, point);
      this.#intercept(event);
      this.#follow();
      return;
    }
    const grabber = this.#hit(ray.origin, ray.direction);
    if (!grabber) return;
    this.#intercept(event);
    if (grabber === "plane") {
      const point = this.#intersect(state, ray);
      if (!point) return;
      this.#drag = {
        kind: "move",
        grabber,
        startPoint: point,
        initialCenter: state.center,
        lastRay: ray,
        moved: false,
      };
    } else if (grabber === "z") {
      this.#drag = { kind: "move", grabber, initialCenter: state.center, lastRay: ray, moved: false };
    } else {
      this.#drag = {
        kind: "rotate",
        grabber,
        startRotation: [...state.rotation] as Drag["startRotation"],
        lastRay: ray,
        moved: false,
      };
    }
    this.#follow();
  }

  #follow() {
    this.#gesture = new AbortController();
    const { signal } = this.#gesture;
    const move = (event: PointerEvent) => {
      if (!this.#drag) return;
      this.#intercept(event);
      this.#move(event);
    };
    const up = (event: PointerEvent) => {
      this.#intercept(event);
      this.#up();
    };
    window.addEventListener("pointermove", move, { capture: true, signal });
    window.addEventListener("pointerup", up, { capture: true, signal });
    window.addEventListener("pointercancel", up, { capture: true, signal });
  }

  #queueWork(work: () => Promise<void>) {
    this.#queue = this.#queue.then(work).catch(() => undefined);
  }

  #move(event: PointerEvent) {
    const drag = this.#drag;
    if (!drag) return;
    const ray = this.#ray(event);
    drag.lastRay = ray;
    if (drag.kind === "line") {
      drag.end = add(this.#linePoint(ray), ray.direction);
      this.#showCutLine(drag.begin!, drag.end);
      return;
    }
    if (drag.kind === "rotate") {
      const request = {
        axis: drag.grabber === "x" ? 0 : 1,
        startRotation: drag.startRotation!,
        rayOrigin: ray.origin,
        rayDirection: ray.direction,
      };
      drag.moved = true;
      if (!drag.snapshot) {
        drag.snapshot = true;
        useCutPlane.getState().startGesture("Rotate cut plane");
      }
      this.#queueWork(() => useCutPlane.getState().dragRotate(request));
      return;
    }
    const state = useCutPlane.getState().state;
    if (!state) return;
    if (drag.grabber === "z") {
      const normal = normalOf(state);
      const start = add(state.center, normal.map((value) => value * state.connectionLength) as Vec3);
      const request = { axis: 2, start, rayOrigin: ray.origin, rayDirection: ray.direction, snap: event.shiftKey };
      drag.moved = true;
      if (!drag.snapshot) {
        drag.snapshot = true;
        useCutPlane.getState().startGesture("Move cut plane");
      }
      this.#queueWork(() => useCutPlane.getState().dragMove(request));
      return;
    }
    const start = drag.startPoint!;
    const request = { axis: 2, start, rayOrigin: ray.origin, rayDirection: ray.direction, snap: event.shiftKey };
    drag.moved = true;
    if (!drag.snapshot) {
      drag.snapshot = true;
      useCutPlane.getState().startGesture("Move cut plane");
    }
    this.#queueWork(async () => {
      await useCutPlane.getState().dragMove(request);
      const next = useCutPlane.getState().state;
      if (!next) return;
      if (!samePosition(next.center, drag.initialCenter!)) drag.moved = true;
      drag.startPoint = this.#intersect(next, drag.lastRay!) ?? drag.startPoint;
    });
  }

  #up() {
    const drag = this.#drag;
    this.#drag = null;
    this.#gesture.abort();
    if (!drag) return;
    if (drag.kind === "line") {
      this.#showCutLine(null, null);
      const request = { begin: drag.begin!, end: drag.end!, rayDirection: drag.rayDirection! };
      this.#queueWork(() => useCutPlane.getState().cutLine(request));
      return;
    }
    if (drag.kind === "rotate") {
      if (drag.moved) useCutPlane.getState().complete();
      return;
    }
    if (drag.grabber === "plane" && !drag.moved) {
      this.#queueWork(() => useCutPlane.getState().flip());
      return;
    }
    if (drag.moved) useCutPlane.getState().complete();
  }

  #showCutLine(begin: Vec3 | null, end: Vec3 | null) {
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

  dispose() {
    this.#listeners.abort();
    this.#gesture.abort();
    this.#showCutLine(null, null);
    if (this.#group) {
      this.scene.remove(this.#group);
      disposeTree(this.#group);
      this.#group = null;
    }
    this.#disposeGeometry?.dispose();
    this.#material.dispose();
    this.#outline.dispose();
    for (const material of this.#handleMaterials) material.dispose();
    delete this.container.dataset.cutPlane;
    delete this.container.dataset.cutGrabbers;
  }
}

function samePosition(a: Vec3, b: Vec3) {
  return a.every((value, index) => Math.abs(value - b[index]) < 1e-9);
}
