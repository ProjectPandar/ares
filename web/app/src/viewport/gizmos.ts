import type { CoordinateType, InstanceFrame, SelectionGeometry } from "@ares-slicer/wasm";
import * as THREE from "three";
import { disposeTree } from "./dispose";
import {
  boxFrame,
  handleFrame,
  handleGizmoFrame,
  previewHandleFrame,
  type HandleFrame,
  type GizmoFrame,
} from "./handleFrame";
import type { InstanceRef, Sphere } from "./instanceDrag";
import { buildMoveGizmo } from "./moveGizmo";
import { buildScaleGizmo, type ScaleHit } from "./scaleGizmo";

/** GLGizmosManager's Move (M), Rotate (R), Scale (S), Flatten (F), Cut (C), Support Painting (L), Color Painting (N), Brim Ears (E), Seam Painting (P), Fuzzy Skin (H), Measure (U), Assemble (Y) and Emboss (T) gizmos. */
export type GizmoMode =
  | "move"
  | "rotate"
  | "scale"
  | "flatten"
  | "cut"
  | "supportPainting"
  | "seamPainting"
  | "fuzzyPainting"
  | "mmuSegmentation"
  | "brimEars"
  | "meshBoolean"
  | "measure"
  | "assemble"
  | "emboss"
  | "svg";

/** The tools that draw the edited copy's bed outline (`render_cut`: GLGizmoFdmSupports.cpp:179, GLGizmoFuzzySkin.cpp:112, GLGizmoMmuSegmentation.cpp:201, GLGizmoSeam.cpp:96). */
export const PAINTING_TOOLS: ReadonlySet<GizmoMode> = new Set([
  "supportPainting",
  "seamPainting",
  "fuzzyPainting",
  "mmuSegmentation",
]);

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
  | {
      kind: "ring";
      axis: THREE.Vector3;
      point: THREE.Vector3;
      center: THREE.Vector3;
    }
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

/**
 * GLGizmoRotate3D (GLGizmoRotate.cpp:235-249, 296): one ring per axis round the selection's
 * bounding sphere centre, of radius `Offset` plus the sphere's radius, in the plane normal to the
 * axis; an invisible thick torus is the press target. Each ring carries its axis in `userData.axis`.
 */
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
    // Tori lie in the XY plane around +z: turn each onto its axis.
    ring.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), axis);
    gizmo.add(ring);
  });
  gizmo.position.copy(sphere.center);
  return { gizmo, radius };
}

/**
 * The open gizmo of the selected instance, if any. Its handles' screen positions are published as
 * `data-gizmo` on the canvas container: the centre and, per axis, the move grabber, a point on the
 * rotate ring or the scale grabber on the axis's positive side (`x`, `y`, the top `z`), and for
 * the scale gizmo the +X+Y corner's `uniform` grabber with its drag pivot, the bottom centre, as
 * the centre. The rotate gizmo also publishes its rings' world centre and radius as `ring`. Color Painting
 * publishes the instance's bounding box `corners`, corner i taking the maximum x, y and z for bits 0, 1 and 2.
 * In Object coordinates the Move and Scale gizmos use the handle frame from the core; World
 * keeps the box's world axes.
 */
export class Gizmos {
  mode: GizmoMode | null = null;
  coordinates: CoordinateType = "world";
  #group: THREE.Group | null = null;
  #axes: [THREE.Vector3, THREE.Vector3, THREE.Vector3] = AXES;
  /** The scale grabbers' world centres, the box's bottom centre and its plane normal. */
  #scale: {
    at: (grabber: number) => THREE.Vector3;
    bottom: THREE.Vector3;
    normal: THREE.Vector3;
  } | null = null;
  #handleFrame: HandleFrame | null = null;
  /** The core's bounding sphere of an instance group's instance, its centre in the group's local frame. */
  #sphere: {
    group: THREE.Object3D;
    center: THREE.Vector3;
    radius: number;
  } | null = null;
  #frame: {
    group: THREE.Object3D;
    frame: HandleFrame;
    matrix: THREE.Matrix4;
  } | null = null;
  #sphereRequest = 0;
  #frameRequest = 0;

  /** `placed` runs when a bounding sphere or handle frame arrives, to place the gizmo with it. */
  constructor(
    readonly scene: THREE.Scene,
    readonly camera: THREE.PerspectiveCamera,
    readonly container: HTMLElement,
    readonly placed: () => void,
  ) {}

  /**
   * GLGizmoRotate::init_data_from_selection reads Selection::get_bounding_sphere on every render
   * (GLGizmoRotate.cpp:170-171, 235-249), and the Move/Scale widgets read the box of
   * get_bounding_box_in_current_reference_system. While the Rotate gizmo is open, `sphereQuery`
   * asks the core for the sphere of `group`'s instance after each scene, selection or gizmo
   * change; in Object coordinates `frameQuery` asks for the handle frame of Move/Scale. Answers
   * are kept in the group's local frame, so the rings and handles follow the group's previewed
   * drags, as the per-render reads do. Until the first answer for a group the gizmo is not shown;
   * an answer is dropped while the gizmo is closed or its request is superseded.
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
      void sphereQuery(group.userData.ref as InstanceRef)
        .then(([x, y, z, radius]) => {
          if (sphereRequest !== this.#sphereRequest) return;
          this.#sphere = { group, center: new THREE.Vector3(x, y, z).applyMatrix4(toLocal), radius };
          this.placed();
        })
        .catch(() => undefined);
    }
    const frameRequest = ++this.#frameRequest;
    if (!group || !frameQuery || coordinates !== "object" || (this.mode !== "move" && this.mode !== "scale")) {
      this.#frame = null;
      return;
    }
    group.updateWorldMatrix(true, false);
    void frameQuery(group.userData.ref as InstanceRef, coordinates)
      .then((frame) => {
        if (frameRequest !== this.#frameRequest) return;
        this.#frame = { group, frame: handleFrame(frame), matrix: group.matrix.clone() };
        this.placed();
      })
      .catch(() => undefined);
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
    if (
      !group ||
      !this.mode ||
      this.mode === "flatten" ||
      this.mode === "cut" ||
      this.mode === "brimEars" ||
      this.mode === "meshBoolean" ||
      this.mode === "measure" ||
      this.mode === "assemble"
    )
      return;
    const box = new THREE.Box3().setFromObject(group);
    if (
      this.mode === "mmuSegmentation" ||
      this.mode === "supportPainting" ||
      this.mode === "seamPainting" ||
      this.mode === "fuzzyPainting"
    ) {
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
      if (this.mode === "scale") {
        handle = previewHandleFrame(group, cached.frame, cached.matrix);
        frame = {
          center: handle.center,
          half: handle.size.clone().multiplyScalar(0.5),
          axes: handle.axes,
        };
      } else {
        const delta = new THREE.Vector3()
          .setFromMatrixPosition(group.matrix)
          .sub(new THREE.Vector3().setFromMatrixPosition(cached.matrix));
        frame = handleGizmoFrame(cached.frame, delta);
        handle = {
          ...cached.frame,
          center: frame.center,
          pivot: cached.frame.pivot.clone().add(delta),
        };
      }
      center = handle.center;
      publishedCenter = center;
    } else {
      frame = boxFrame(box);
      center = sphere?.center ?? frame.center;
      publishedCenter = center;
    }
    const height = this.container.clientHeight;
    // World length of one screen pixel at the gizmo centre (`GLGizmoBase::INV_ZOOM`, GLCanvas3D.cpp:10477).
    const pixel =
      (2 *
        this.camera.position.distanceTo(center) *
        Math.tan(THREE.MathUtils.degToRad(this.camera.getEffectiveFOV() / 2))) /
      height;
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
      // A point on each ring: X's ring towards +y, Y's and Z's towards +x.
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
    // `hit` raycasts the world matrices, which a render would only update after a press that
    // can come first; the handles are pressable from the moment `data-gizmo` publishes them.
    this.#group.updateMatrixWorld(true);
    this.container.dataset.gizmo = JSON.stringify({
      mode: this.mode,
      coordinates: this.coordinates,
      center: this.#screen(publishedCenter),
      ...Object.fromEntries(Object.entries(handles).map(([name, point]) => [name, this.#screen(point)])),
      ring,
    });
  }

  /** Places the open gizmo on a whole selection's world box and bounding sphere. */
  placeSelection(geometry: SelectionGeometry, scaleAxisEnabled: boolean) {
    const axes = geometry.axes.map((axis) => new THREE.Vector3(...axis)) as [
      THREE.Vector3,
      THREE.Vector3,
      THREE.Vector3,
    ];
    if (this.#group) {
      this.scene.remove(this.#group);
      disposeTree(this.#group);
      this.#group = null;
    }
    this.#scale = null;
    this.#handleFrame = null;
    delete this.container.dataset.gizmo;
    if (
      !this.mode ||
      this.mode === "flatten" ||
      this.mode === "cut" ||
      this.mode === "brimEars" ||
      this.mode === "measure" ||
      this.mode === "assemble"
    )
      return;
    const center = new THREE.Vector3(...geometry.center);
    const size = new THREE.Vector3(...geometry.size);
    const sphere = new THREE.Sphere(new THREE.Vector3(...geometry.sphereCenter), geometry.sphereRadius);
    const height = this.container.clientHeight;
    const pixel =
      (2 *
        this.camera.position.distanceTo(center) *
        Math.tan(THREE.MathUtils.degToRad(this.camera.getEffectiveFOV() / 2))) /
      height;
    const handles: Record<string, THREE.Vector3> = {};
    let ring: { center: number[]; radius: number } | undefined;
    let publishedCenter = center;
    if (this.mode === "move") {
      const frame = {
        center,
        half: size.clone().multiplyScalar(0.5),
        axes,
      };
      const built = buildMoveGizmo(frame, pixel);
      this.#group = built.gizmo;
      this.#axes = axes;
      NAMES.forEach((name, index) => (handles[name] = built.tips[index]));
    } else if (this.mode === "rotate") {
      const built = buildRotateGizmo(sphere, pixel);
      this.#group = built.gizmo;
      this.#axes = AXES;
      handles.x = new THREE.Vector3(0, built.radius, 0).add(sphere.center);
      handles.y = new THREE.Vector3(built.radius, 0, 0).add(sphere.center);
      handles.z = new THREE.Vector3(built.radius, 0, 0).add(sphere.center);
      ring = { center: sphere.center.toArray(), radius: built.radius };
    } else if (this.mode === "scale") {
      const frame = {
        center,
        half: size.clone().multiplyScalar(0.5),
        axes,
      };
      const built = buildScaleGizmo(frame, pixel, scaleAxisEnabled);
      this.#group = built.gizmo;
      this.#axes = axes;
      this.#scale = {
        at: built.at,
        bottom: built.bottom,
        normal: built.normal,
      };
      if (built.has(1)) handles.x = built.at(1);
      if (built.has(3)) handles.y = built.at(3);
      if (built.has(5)) handles.z = built.at(5);
      handles.uniform = built.at(8);
      publishedCenter = built.bottom;
    } else return;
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

  /** The container pixel of world `point`. */
  #screen(point: THREE.Vector3) {
    const projected = point.clone().project(this.camera);
    const { clientWidth: width, clientHeight: height } = this.container;
    return [((projected.x + 1) / 2) * width, ((1 - projected.y) / 2) * height].map(Math.round);
  }

  hit(raycaster: THREE.Raycaster): GizmoHit | null {
    // The scale gizmo's lines take no press; a drawn grabber takes it before a touch sleeve of a
    // neighbour (the grabbers' own picking, GLGizmoBase::Grabber::render).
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
