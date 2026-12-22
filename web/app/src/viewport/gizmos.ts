import * as THREE from "three";
import { disposeTree } from "./dispose";
import type { InstanceRef, Sphere } from "./instanceDrag";
import { buildMoveGizmo } from "./moveGizmo";
import { buildScaleGizmo, type ScaleHit } from "./scaleGizmo";

/** GLGizmosManager's Move (M), Rotate (R), Scale (S), Flatten (F), Cut (C) and Color Painting (N) gizmos. */
export type GizmoMode = "move" | "rotate" | "scale" | "flatten" | "cut" | "mmuSegmentation";

/** A press on a gizmo: a move arrow or a rotate ring, about `center`, or a scale grabber. */
export type GizmoHit =
  { kind: "axis" | "ring"; axis: THREE.Vector3; point: THREE.Vector3; center: THREE.Vector3 } | ScaleHit;

/** `GLGizmoBase::AXES_COLOR`, the Bed3D axis colours. */
const AXIS_COLORS = [0xff3c5b, 0x64c818, 0x2f88e9];
const AXES = [new THREE.Vector3(1, 0, 0), new THREE.Vector3(0, 1, 0), new THREE.Vector3(0, 0, 1)];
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
 */
export class Gizmos {
  mode: GizmoMode | null = null;
  #group: THREE.Group | null = null;
  /** The scale grabbers' world centres and the box's bottom centre. */
  #scale: { at: (grabber: number) => THREE.Vector3; bottom: THREE.Vector3 } | null = null;
  /** The core's bounding sphere of an instance group's instance, its centre in the group's local frame. */
  #sphere: { group: THREE.Object3D; center: THREE.Vector3; radius: number } | null = null;
  #sphereRequest = 0;

  /** `placed` runs when a bounding sphere arrives, to place the rotate gizmo with it. */
  constructor(
    readonly scene: THREE.Scene,
    readonly camera: THREE.PerspectiveCamera,
    readonly container: HTMLElement,
    readonly placed: () => void,
  ) {}

  /**
   * GLGizmoRotate::init_data_from_selection reads Selection::get_bounding_sphere on every render
   * (GLGizmoRotate.cpp:170-171, 235-249). While the Rotate gizmo is open, `query` asks the core for
   * the sphere of `group`'s instance after each scene, selection or gizmo change. The answer is kept
   * in the group's local frame, so the rings follow the group's previewed drags, as the per-render
   * read does. Until the first answer for a group the rings are not shown; the answer is dropped
   * while the gizmo is closed.
   */
  refresh(group: THREE.Object3D | undefined, query: ((target: InstanceRef) => Promise<Sphere>) | undefined) {
    const request = ++this.#sphereRequest;
    if (!group || !query || this.mode !== "rotate") {
      this.#sphere = null;
      return;
    }
    group.updateWorldMatrix(true, false);
    const toLocal = group.matrixWorld.clone().invert();
    void query(group.userData.ref as InstanceRef).then(([x, y, z, radius]) => {
      if (request !== this.#sphereRequest) return;
      this.#sphere = { group, center: new THREE.Vector3(x, y, z).applyMatrix4(toLocal), radius };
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
    const known = this.mode === "rotate" && this.#sphere?.group === group ? this.#sphere : null;
    const sphere = known && new THREE.Sphere(known.center.clone().applyMatrix4(group.matrixWorld), known.radius);
    if (this.mode === "rotate" && !sphere) return;
    const center = sphere?.center ?? box.getCenter(new THREE.Vector3());
    const height = this.container.clientHeight;
    // World length of one screen pixel at the gizmo centre.
    const pixel =
      (2 * this.camera.position.distanceTo(center) * Math.tan(THREE.MathUtils.degToRad(this.camera.fov / 2))) / height;
    const handles: Record<string, THREE.Vector3> = {};
    let ring: { center: number[]; radius: number } | undefined;
    if (this.mode === "move") {
      const { gizmo, tips } = buildMoveGizmo(box, pixel);
      this.#group = gizmo;
      NAMES.forEach((name, index) => (handles[name] = tips[index]));
    } else if (this.mode === "rotate") {
      const { gizmo, radius } = buildRotateGizmo(sphere!, pixel);
      this.#group = gizmo;
      // A point on each ring: X's ring towards +y, Y's and Z's towards +x.
      handles.x = new THREE.Vector3(0, radius, 0).add(center);
      handles.y = new THREE.Vector3(radius, 0, 0).add(center);
      handles.z = new THREE.Vector3(radius, 0, 0).add(center);
      ring = { center: center.toArray(), radius };
    } else {
      const { gizmo, at, bottom } = buildScaleGizmo(box, pixel);
      this.#group = gizmo;
      this.#scale = { at, bottom };
      Object.assign(handles, { x: at(1), y: at(3), z: at(5), uniform: at(8) });
    }
    this.scene.add(this.#group);
    // `hit` raycasts the world matrices, which a render would only update after a press that
    // can come first; the handles are pressable from the moment `data-gizmo` publishes them.
    this.#group.updateMatrixWorld(true);
    this.container.dataset.gizmo = JSON.stringify({
      mode: this.mode,
      center: this.#screen(this.#scale?.bottom ?? center),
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
          .filter(({ object }) => object.userData.axis || object.userData.grabber !== undefined)
      : [];
    const hit = hits.find(({ object }) => ((object as THREE.Mesh).material as THREE.Material).visible) ?? hits[0];
    if (!hit) return null;
    if (this.mode === "scale") {
      const { grabber } = hit.object.userData as { grabber: number };
      return { kind: "grabber", grabber, point: this.#scale!.at(grabber), bottom: this.#scale!.bottom.clone() };
    }
    return {
      kind: this.mode === "move" ? "axis" : "ring",
      axis: hit.object.userData.axis as THREE.Vector3,
      point: hit.point,
      center: this.#group!.position.clone(),
    };
  }

  dispose() {
    if (this.#group) disposeTree(this.#group);
  }
}
