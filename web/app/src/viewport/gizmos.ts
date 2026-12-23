import type { CoordinateType, InstanceFrame } from "@ares-slicer/wasm";
import * as THREE from "three";
import { disposeTree } from "./dispose";
import { boxFrame, handleFrame, type HandleFrame, type GizmoFrame } from "./handleFrame";
import type { InstanceRef, Sphere } from "./instanceDrag";
import { buildMoveGizmo } from "./moveGizmo";
import { buildScaleGizmo, type ScaleHit } from "./scaleGizmo";

/** GLGizmosManager's Move (M), Rotate (R), Scale (S), Flatten (F), Cut (C) and Color Painting (N) gizmos. */
export type GizmoMode = "move" | "rotate" | "scale" | "flatten" | "cut" | "mmuSegmentation";

/** A press on a gizmo: a move arrow, a rotate ring, or a scale grabber. */
export type GizmoHit =
  | {
      kind: "axis";
      axis: THREE.Vector3;
      axisIndex: 0 | 1 | 2;
      point: THREE.Vector3;
      center: THREE.Vector3;
      coordinates: CoordinateType;
      frame?: HandleFrame;
    }
  | { kind: "ring"; axis: THREE.Vector3; point: THREE.Vector3; center: THREE.Vector3 }
  | (ScaleHit & { coordinates: CoordinateType; frame?: HandleFrame });

/** `GLGizmoBase::AXES_COLOR`, the Bed3D axis colours. */
const AXIS_COLORS = [0xff3c5b, 0x64c818, 0x2f88e9];
const AXES: [THREE.Vector3, THREE.Vector3, THREE.Vector3] = [
  new THREE.Vector3(1, 0, 0),
  new THREE.Vector3(0, 1, 0),
  new THREE.Vector3(0, 0, 1),
];
const NAMES = ["x", "y", "z"] as const;
/** `GLGizmoRotate::Offset` (GLGizmoRotate.cpp:49) and the 44 px touch target. */
const RING_OFFSET = 5;
const RING_HIT_PX = 22;

function buildRotateGizmo(sphere: THREE.Sphere, pixel: number) {
  const gizmo = new THREE.Group();
  const radius = RING_OFFSET + sphere.radius;
  AXES.forEach((axis, index) => {
    const ring = new THREE.Group();
    const line = new THREE.Mesh(
      new THREE.TorusGeometry(radius, pixel, 6, 96),
      new THREE.MeshBasicMaterial({ color: AXIS_COLORS[index], depthTest: false }),
    );
    const sleeve = new THREE.Mesh(
      new THREE.TorusGeometry(radius, RING_HIT_PX * pixel, 6, 48),
      new THREE.MeshBasicMaterial({ visible: false }),
    );
    for (const mesh of [line, sleeve]) {
      mesh.userData.axis = axis;
      mesh.renderOrder = 1;
    }
    ring.add(line, sleeve);
    ring.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), axis);
    gizmo.add(ring);
  });
  gizmo.position.copy(sphere.center);
  return { gizmo, radius };
}

/**
 * The open gizmo of the selected instance. Its handles' screen positions are published as
 * `data-gizmo`: the centre and the move/scale handle points, and the rotate rings' sphere.
 * In Object coordinates the Move and Scale gizmos use the handle frame from the core; World
 * keeps the box's world axes.
 */
export class Gizmos {
  mode: GizmoMode | null = null;
  coordinates: CoordinateType = "world";
  #group: THREE.Group | null = null;
  #axes: [THREE.Vector3, THREE.Vector3, THREE.Vector3] = AXES;
  #scale: { at: (grabber: number) => THREE.Vector3; bottom: THREE.Vector3; normal: THREE.Vector3 } | null = null;
  #handleFrame: HandleFrame | null = null;
  #sphere: { group: THREE.Object3D; center: THREE.Vector3; radius: number } | null = null;
  #frame: { group: THREE.Object3D; frame: HandleFrame; matrix: THREE.Matrix4 } | null = null;
  #sphereRequest = 0;
  #frameRequest = 0;

  constructor(
    readonly scene: THREE.Scene,
    readonly camera: THREE.PerspectiveCamera,
    readonly container: HTMLElement,
    readonly placed: () => void,
  ) {}

  /**
   * Asks for the rotate bounding sphere or the Object handle frame when needed. Answers are kept
   * in the group's local frame and placed when they arrive; stale requests are dropped.
   */
  refresh(
    group: THREE.Object3D | undefined,
    sphereQuery: ((target: InstanceRef) => Promise<Sphere>) | undefined,
    frameQuery: ((target: InstanceRef, coordinates: CoordinateType) => Promise<InstanceFrame>) | undefined,
    coordinates: CoordinateType,
  ) {
    this.coordinates = coordinates;
    const sphereRequest = ++this.#sphereRequest;
    if (!group || !sphereQuery || this.mode !== "rotate") {
      this.#sphere = null;
    } else {
      group.updateWorldMatrix(true, false);
      const toLocal = group.matrixWorld.clone().invert();
      void sphereQuery(group.userData.ref as InstanceRef).then(([x, y, z, radius]) => {
        if (sphereRequest !== this.#sphereRequest) return;
        this.#sphere = { group, center: new THREE.Vector3(x, y, z).applyMatrix4(toLocal), radius };
        this.placed();
      });
    }
    const frameRequest = ++this.#frameRequest;
    if (!group || !frameQuery || coordinates !== "object" || (this.mode !== "move" && this.mode !== "scale")) {
      this.#frame = null;
      return;
    }
    group.updateWorldMatrix(true, false);
    void frameQuery(group.userData.ref as InstanceRef, coordinates).then((frame) => {
      if (frameRequest !== this.#frameRequest) return;
      this.#frame = { group, frame: handleFrame(frame), matrix: group.matrix.clone() };
      this.placed();
    });
  }

  /** Places the open gizmo on the instance `group`, or removes it. */
  place(group: THREE.Object3D | null) {
    if (this.#group) {
      this.scene.remove(this.#group);
      disposeTree(this.#group);
      this.#group = null;
    }
    this.#scale = null;
    this.#handleFrame = null;
    delete this.container.dataset.gizmo;
    if (!group || !this.mode || this.mode === "flatten" || this.mode === "cut") return;
    const box = new THREE.Box3().setFromObject(group);
    if (this.mode === "mmuSegmentation") {
      const { min, max } = box;
      const corner = (i: number) =>
        new THREE.Vector3(i & 1 ? max.x : min.x, i & 2 ? max.y : min.y, i & 4 ? max.z : min.z);
      const corners = [...Array(8).keys()].map((i) => this.#screen(corner(i)));
      this.container.dataset.gizmo = JSON.stringify({ mode: this.mode, corners });
      return;
    }
    const objectHandles = (this.mode === "move" || this.mode === "scale") && this.coordinates === "object";
    const cached = objectHandles && this.#frame?.group === group ? this.#frame : null;
    if (objectHandles && !cached) return;
    const known = this.mode === "rotate" && this.#sphere?.group === group ? this.#sphere : null;
    const sphere = known && new THREE.Sphere(known.center.clone().applyMatrix4(group.matrixWorld), known.radius);
    if (this.mode === "rotate" && !sphere) return;

    let frame: GizmoFrame;
    let handle: HandleFrame | null = null;
    let center: THREE.Vector3;
    let publishedCenter: THREE.Vector3;
    if (cached) {
      const delta = new THREE.Vector3()
        .setFromMatrixPosition(group.matrix)
        .sub(new THREE.Vector3().setFromMatrixPosition(cached.matrix));
      handle = {
        ...cached.frame,
        center: cached.frame.center.clone().add(delta),
        pivot: cached.frame.pivot.clone().add(delta),
      };
      frame = {
        center: handle.center,
        half: handle.size.clone().multiplyScalar(0.5),
        axes: handle.axes,
      };
      center = handle.center;
      publishedCenter = center;
    } else {
      frame = boxFrame(box);
      center = sphere?.center ?? frame.center;
      publishedCenter = center;
    }
    const height = this.container.clientHeight;
    const pixel =
      (2 * this.camera.position.distanceTo(center) * Math.tan(THREE.MathUtils.degToRad(this.camera.fov / 2))) / height;
    const handles: Record<string, THREE.Vector3> = {};
    let ring: { center: number[]; radius: number } | undefined;
    if (this.mode === "move") {
      const { gizmo, tips } = buildMoveGizmo(frame, pixel);
      this.#group = gizmo;
      this.#axes = frame.axes;
      this.#handleFrame = handle;
      NAMES.forEach((name, index) => (handles[name] = tips[index]));
    } else if (this.mode === "rotate") {
      const { gizmo, radius } = buildRotateGizmo(sphere!, pixel);
      this.#group = gizmo;
      this.#axes = AXES;
      handles.x = new THREE.Vector3(0, radius, 0).add(center);
      handles.y = new THREE.Vector3(radius, 0, 0).add(center);
      handles.z = new THREE.Vector3(radius, 0, 0).add(center);
      ring = { center: center.toArray(), radius };
    } else {
      const { gizmo, at, bottom, normal } = buildScaleGizmo(frame, pixel);
      this.#group = gizmo;
      this.#axes = frame.axes;
      this.#scale = { at, bottom, normal };
      this.#handleFrame = handle;
      Object.assign(handles, { x: at(1), y: at(3), z: at(5), uniform: at(8) });
      publishedCenter = bottom;
    }
    this.scene.add(this.#group);
    this.#group.updateMatrixWorld(true);
    this.container.dataset.gizmo = JSON.stringify({
      mode: this.mode,
      coordinates: this.coordinates,
      center: this.#screen(publishedCenter),
      ...Object.fromEntries(Object.entries(handles).map(([name, point]) => [name, this.#screen(point)])),
      ring,
    });
  }

  #screen(point: THREE.Vector3) {
    const projected = point.clone().project(this.camera);
    const { clientWidth: width, clientHeight: height } = this.container;
    return [((projected.x + 1) / 2) * width, ((1 - projected.y) / 2) * height].map(Math.round);
  }

  hit(raycaster: THREE.Raycaster): GizmoHit | null {
    const hits = this.#group
      ? raycaster
          .intersectObject(this.#group, true)
          .filter(
            ({ object }) =>
              object.userData.axis || object.userData.axisIndex !== undefined || object.userData.grabber !== undefined,
          )
      : [];
    const hit = hits.find(({ object }) => ((object as THREE.Mesh).material as THREE.Material).visible) ?? hits[0];
    if (!hit) return null;
    if (this.mode === "scale") {
      const { grabber } = hit.object.userData as { grabber: number };
      const scale = this.#scale!;
      return {
        kind: "grabber",
        grabber,
        point: scale.at(grabber),
        bottom: scale.bottom.clone(),
        normal: scale.normal.clone(),
        coordinates: this.coordinates,
        frame: this.#handleFrame ?? undefined,
      };
    }
    if (this.mode === "move") {
      const axisIndex = hit.object.userData.axisIndex as 0 | 1 | 2;
      return {
        kind: "axis",
        axis: this.#axes[axisIndex].clone(),
        axisIndex,
        point: hit.point,
        center: this.#group!.position.clone(),
        coordinates: this.coordinates,
        frame: this.#handleFrame ?? undefined,
      };
    }
    return {
      kind: "ring",
      axis: hit.object.userData.axis as THREE.Vector3,
      point: hit.point,
      center: this.#group!.position.clone(),
    };
  }

  dispose() {
    if (this.#group) disposeTree(this.#group);
  }
}
