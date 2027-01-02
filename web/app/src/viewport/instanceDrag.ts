import * as THREE from "three";
import { showToolError } from "../state/toolError";
import { viewerProbesEnabled } from "./viewerProbe";
import type {
  CoordinateType,
  InstanceFrame,
  SelectionGeometry,
  SelectionMode,
  SelectionTransformOperation,
} from "@ares-slicer/wasm";
import type { OrbitControls } from "three/addons/controls/OrbitControls.js";
import type { GizmoHit } from "./gizmos";
import { objectScaleMatrix } from "./handleFrame";
import { groupModelPartHull } from "./hullPoints";
import { grabberAxes, scaleRatio } from "./scaleGizmo";
import {
  beginSelectionDrag,
  selectionIncludesGroup,
  type SelectionDragData,
  type SelectionKey,
  type SelectionPreview,
} from "./selectionDrag";

/** An instance by its `Scene.objects` index and its `instances` index. */
export type InstanceRef = { object: number; instance: number };

type Vec3 = [number, number, number];
/** `Selection::get_bounding_sphere`: centre `[x, y, z]` and radius. */
export type Sphere = [number, number, number, number];

/**
 * `start` runs on the first step of a drag (the press selects the instance, GLCanvas3D::on_mouse).
 * `sphere` answers the instance's bounding sphere: the rotate gizmo's rings and, once per ring
 * press, the point the turn is about (its centre).
 * On release one call commits the drag's total since the press, as GLCanvas3D::do_move /
 * do_rotate / do_scale do: a world displacement, world-axis angles in radians, or relative world
 * factors.
 */
export type EditHandlers = {
  start: (target: InstanceRef) => void;
  sphere: (target: InstanceRef) => Promise<Sphere>;
  frame: (target: InstanceRef, coordinates: CoordinateType) => Promise<InstanceFrame>;
  move: (target: InstanceRef, displacement: Vec3, coordinates: CoordinateType) => Promise<void>;
  rotate: (target: InstanceRef, radians: Vec3) => Promise<void>;
  scale: (target: InstanceRef, factor: Vec3, coordinates: CoordinateType) => Promise<void>;
  selection?: SelectionHandlers;
};

/** The selection path's handlers: explicit mode and keys, cached geometry query, one commit call. */
export type SelectionHandlers = {
  state: () => {
    mode: SelectionMode;
    keys: readonly SelectionKey[];
    single: boolean;
  } | null;
  geometry: (keys: readonly number[], coordinates: CoordinateType) => Promise<SelectionGeometry>;
  transform: (mode: SelectionMode, keys: readonly number[], operation: SelectionTransformOperation) => Promise<void>;
};

/** What a pointer press landed on: an instance body, or one of its gizmo's handles, and the instance's model group. */
export type DragHit = {
  target: InstanceRef;
  group: THREE.Object3D;
  point: THREE.Vector3;
  gizmo: GizmoHit | null;
};

/** The instance drag hit under `raycaster`: a gizmo handle or an instance's model mesh. */
export function instanceDragHit(
  models: THREE.Group,
  visible: boolean,
  gizmos: { hit(raycaster: THREE.Raycaster): GizmoHit | null },
  selection: { group(): THREE.Object3D | undefined },
  raycaster: THREE.Raycaster,
): DragHit | null {
  if (!visible) return null;
  const gizmo = gizmos.hit(raycaster);
  const hit = gizmo ? null : raycaster.intersectObject(models, true)[0];
  const group = gizmo ? selection.group()! : hit?.object.parent;
  return group ? { target: group.userData.ref as InstanceRef, group, point: gizmo?.point ?? hit!.point, gizmo } : null;
}

/** What a drag preview shows: the instance and its world delta since the press. */
export type DragPreview = { target: InstanceRef; delta: THREE.Matrix4 };

/** The viewport's side of a drag: its hit test, the redraw after the previewed group moved, its end and a press blocker. */
export type DragScene = {
  hit: (raycaster: THREE.Raycaster) => DragHit | null;
  previewed: (preview: DragPreview) => void;
  ended: (committed: boolean) => void;
  blocked?: (event: PointerEvent) => boolean;
  selection?: () => SelectionDragData | null;
};

/**
 * A drag in progress. Like `Selection::setup_cache` it keeps from the press the group's matrix, its
 * box centre (`dragging_center`) and, for a ring, the core's rotation pivot (`rotation_pivot`, null
 * until the core answers); the total so far is a displacement, a ring angle or a scale ratio.
 * `last` is the pointer's last point on the drag's line, plane or ring.
 */
type Drag = DragHit & {
  matrix: THREE.Matrix4;
  center: THREE.Vector3;
  pivot: THREE.Vector3 | null;
  hull: THREE.Vector3[] | null;
  last: THREE.Vector3;
  started: boolean;
  displacement: THREE.Vector3;
  angle: number;
  ratio: number;
  selection?: { data: SelectionDragData; preview: SelectionPreview };
};

const UP = new THREE.Vector3(0, 0, 1);
/** `SINKING_MIN_Z_THRESHOLD` (`Model.hpp:1968`): Selection::ensure_not_below_bed raises a previewed instance. */
const SINKING_MIN_Z_THRESHOLD = 0.05;

/** Exact world top of the drawn model-part meshes (`Selection::ensure_not_below_bed`). */
function modelPartTop(group: THREE.Object3D, hull: () => THREE.Vector3[]): number {
  const cheap = new THREE.Box3();
  let hasParts = false;
  group.traverse((node) => {
    if (node instanceof THREE.Mesh && node.userData.volumeType === "ModelPart") {
      hasParts = true;
      cheap.expandByObject(node, false);
    }
  });
  if (!hasParts) return Infinity;
  if (cheap.min.z >= SINKING_MIN_Z_THRESHOLD) return cheap.max.z;
  const e = group.matrixWorld.elements;
  let maxZ = -Infinity;
  for (const point of hull()) {
    const z = e[2] * point.x + e[6] * point.y + e[10] * point.z + e[14];
    if (z > maxZ) maxZ = z;
  }
  return maxZ;
}

/**
 * GLCanvas3D::on_mouse dragging (`m_mouse.drag`): a press on an instance starts a move on the
 * horizontal plane through the pressed point, a press on a GLGizmoMove3D arrow a move along its
 * axis, a press on a GLGizmoRotate3D ring a turn about its axis by the angle the pointer sweeps
 * about the ring's centre (GLGizmoRotate::on_dragging), a press on a GLGizmoScale3D grabber a
 * scale of its axes by its ratio (GLGizmoScale3D::on_dragging). While dragging only the
 * instance's group moves, by the total since the press (Selection::translate / rotate /
 * scale_and_translate from `m_cache`); the release commits it once. Orbiting stays off for the
 * gesture. The previewed matrix is published as the canvas's `data-drag-matrix` while the drag
 * lasts.
 */
export function attachInstanceDrag(
  canvas: HTMLCanvasElement,
  controls: OrbitControls,
  camera: THREE.Camera,
  scene: DragScene,
  edit: () => EditHandlers | undefined,
  signal: AbortSignal,
) {
  let drag: Drag | null = null;
  let showMatrices = false;
  const raycaster = new THREE.Raycaster();
  const ray = (event: PointerEvent) => {
    const rect = canvas.getBoundingClientRect();
    const pointer = new THREE.Vector2(
      ((event.clientX - rect.left) / rect.width) * 2 - 1,
      -((event.clientY - rect.top) / rect.height) * 2 + 1,
    );
    raycaster.setFromCamera(pointer, camera);
    return raycaster;
  };
  const preview = (current: Drag) => {
    const absolute = objectPreview(current);
    if (absolute) {
      current.group.matrix.copy(absolute);
    } else {
      const total = transform(current);
      if (!total) return;
      current.group.matrix.multiplyMatrices(total, current.matrix);
    }
    current.group.updateMatrixWorld(true);
    if (!current.gizmo || current.gizmo.kind === "axis") {
      const maxZ = modelPartTop(current.group, () => (current.hull ??= groupModelPartHull(current.group)));
      if (maxZ < SINKING_MIN_Z_THRESHOLD) {
        current.group.matrix.elements[14] += SINKING_MIN_Z_THRESHOLD - maxZ;
        current.group.updateMatrixWorld(true);
      }
    }
    canvas.dataset.dragMatrix = JSON.stringify(current.group.matrix.toArray());
    const delta = current.group.matrix.clone().multiply(current.matrix.clone().invert());
    scene.previewed({ target: current.target, delta });
  };
  // Capture phase: decided before OrbitControls sees the press.
  canvas.addEventListener(
    "pointerdown",
    (event) => {
      if (event.button !== 0 || scene.blocked?.(event)) return;
      const pressed = scene.hit(ray(event));
      if (!pressed) return;
      showMatrices = viewerProbesEnabled();
      const { gizmo, group } = pressed;
      const selectionData = scene.selection?.() ?? null;
      const selection =
        selectionData !== null && (gizmo !== null || selectionIncludesGroup(selectionData, group))
          ? selectionData
          : null;
      const last = gizmo?.kind === "ring" ? planePoint(ray(event).ray, gizmo.center, gizmo.axis) : pressed.point;
      if (!last) return;
      const center = selection
        ? new THREE.Vector3(...selection.geometry.center)
        : new THREE.Box3().setFromObject(group).getCenter(new THREE.Vector3());
      const current: Drag = {
        ...pressed,
        matrix: group.matrix.clone(),
        center,
        pivot: selection ? new THREE.Vector3(...selection.geometry.sphereCenter) : null,
        hull: null,
        last,
        started: false,
        displacement: new THREE.Vector3(),
        angle: 0,
        ratio: 1,
        selection: selection ? { data: selection, preview: beginSelectionDrag(selection) } : undefined,
      };
      drag = current;
      // The original keeps tracking the mouse outside the canvas (`GLCanvas3D.cpp:5054-5056,5286-5287`).
      canvas.setPointerCapture(event.pointerId);
      controls.enabled = false;
      if (gizmo?.kind === "ring" && !selection) {
        void edit()!
          .sphere(pressed.target)
          .then(([x, y, z]) => {
            current.pivot = new THREE.Vector3(x, y, z);
            if (drag === current && current.started) preview(current);
          })
          .catch(() => undefined);
      }
    },
    { capture: true, signal },
  );
  canvas.addEventListener(
    "pointermove",
    (event) => {
      const handlers = edit();
      if (!drag || !handlers || !step(drag, ray(event).ray, event.shiftKey)) return;
      if (!drag.started) {
        drag.started = true;
        if (!drag.selection) handlers.start(drag.target);
      }
      if (drag.selection) previewSelection(drag, canvas, scene, showMatrices);
      else preview(drag);
    },
    { signal },
  );
  const restoreDrag = (current: Drag) => {
    if (current.selection) current.selection.preview.restore();
    else {
      current.group.matrix.copy(current.matrix);
      current.group.updateMatrixWorld(true);
    }
  };
  const end = (cancel = false) => {
    if (!drag) return;
    const current = drag;
    const handlers = edit();
    drag = null;
    delete canvas.dataset.dragMatrix;
    delete canvas.dataset.dragMatrices;
    controls.enabled = true;
    if (cancel || !current.started || !handlers) {
      restoreDrag(current);
      scene.ended(false);
      return;
    }
    const committed = current.selection
      ? current.selection.data.transform(selectionOperation(current))
      : commit(current, handlers);
    void committed.then(
      () => scene.ended(true),
      (error: unknown) => {
        showToolError(error);
        restoreDrag(current);
        scene.ended(false);
      },
    );
  };
  canvas.addEventListener("pointerup", () => end(), { signal });
  canvas.addEventListener("pointercancel", () => end(true), { signal });
  window.addEventListener(
    "keydown",
    (event) => {
      if (event.key !== "Escape" || !drag) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      end(true);
    },
    { capture: true, signal },
  );
}

/** The selection drag's total as the core `transformSelection` operation. */
function selectionOperation(drag: Drag): SelectionTransformOperation {
  const { gizmo } = drag;
  if (gizmo?.kind === "grabber") {
    return {
      kind: "scale",
      factor: scaleFactor(gizmo.grabber, drag.ratio),
      coordinates: "world",
    };
  }
  if (gizmo?.kind === "ring") {
    return {
      kind: "rotate",
      radians: gizmo.axis.toArray().map((component) => component * drag.angle) as Vec3,
    };
  }
  if (gizmo?.kind === "axis" && gizmo.coordinates === "object") {
    const displacement: Vec3 = [0, 0, 0];
    displacement[gizmo.axisIndex] = drag.displacement.dot(gizmo.axis);
    return { kind: "translate", displacement, coordinates: "object" };
  }
  return {
    kind: "translate",
    displacement: drag.displacement.toArray() as Vec3,
    coordinates: "world",
  };
}

/** The selection drag's preview: the same world delta on every selected group or volume. */
function previewSelection(drag: Drag, canvas: HTMLCanvasElement, scene: DragScene, showMatrices: boolean) {
  const selection = drag.selection;
  if (!selection) return;
  const { gizmo } = drag;
  let kind: "translate" | "rotate" | "scale";
  let delta: THREE.Matrix4;
  const rotation = new THREE.Vector3();
  if (gizmo?.kind === "grabber") {
    kind = "scale";
    const [x, y, z] = scaleFactor(gizmo.grabber, drag.ratio);
    delta = about(drag.center, new THREE.Matrix4().makeScale(x, y, z));
  } else if (gizmo?.kind === "ring") {
    kind = "rotate";
    rotation.copy(gizmo.axis).multiplyScalar(drag.angle);
    delta = about(drag.pivot ?? drag.center, new THREE.Matrix4().makeRotationAxis(gizmo.axis, drag.angle));
  } else {
    kind = "translate";
    delta = new THREE.Matrix4().makeTranslation(drag.displacement.x, drag.displacement.y, drag.displacement.z);
  }
  const objectTranslation =
    kind === "translate" && gizmo?.kind === "axis" && gizmo.coordinates === "object"
      ? (() => {
          const local = new THREE.Vector3();
          local.setComponent(gizmo.axisIndex, drag.displacement.dot(gizmo.axis));
          return local;
        })()
      : undefined;
  const previewed = selection.preview.preview(kind, delta, rotation, objectTranslation);
  canvas.dataset.dragMatrix = JSON.stringify(selection.preview.matrix().toArray());
  if (showMatrices) {
    canvas.dataset.dragMatrices = JSON.stringify(
      selection.data.allGroups
        .filter((group) =>
          selection.data.keys.some(([object, , instance]) => {
            const ref = group.userData.ref as { object: number; instance: number } | undefined;
            return ref?.object === object && ref.instance === instance;
          }),
        )
        .map((group) => {
          group.updateWorldMatrix(true, false);
          return group.matrix.toArray();
        }),
    );
  }
  scene.previewed(previewed);
}

/**
 * Adds the pointer's move along `line` to the drag's total; false when its point on the drag's
 * line, plane or ring did not change.
 */
function step(drag: Drag, line: THREE.Ray, snap: boolean) {
  const { gizmo } = drag;
  if (gizmo?.kind === "grabber") {
    const ratio = scaleRatio(line, gizmo, snap);
    // do_scale_along_axis and do_scale_uniform take only a positive ratio.
    if (ratio <= 0 || ratio === drag.ratio) return false;
    drag.ratio = ratio;
    return true;
  }
  if (gizmo?.kind === "ring") {
    const point = planePoint(line, gizmo.center, gizmo.axis);
    if (!point || point.equals(drag.last)) return false;
    const from = drag.last.clone().sub(gizmo.center);
    const to = point.clone().sub(gizmo.center);
    drag.angle += Math.atan2(from.clone().cross(to).dot(gizmo.axis), from.dot(to));
    drag.last = point;
    return true;
  }
  const point = gizmo ? axisPoint(line, drag.point, gizmo.axis) : planePoint(line, drag.point, UP);
  if (!point || point.equals(drag.last)) return false;
  drag.last = point;
  drag.displacement.subVectors(point, drag.point);
  return true;
}

/**
 * The drag's world transform since the press: the scale about the box centre, the turn about the
 * rotation pivot (none until the core answers it), or the displacement.
 */
function transform(drag: Drag): THREE.Matrix4 | null {
  const { gizmo } = drag;
  if (gizmo?.kind === "grabber") {
    const [x, y, z] = scaleFactor(gizmo.grabber, drag.ratio);
    return about(drag.center, new THREE.Matrix4().makeScale(x, y, z));
  }
  if (gizmo?.kind === "ring")
    return drag.pivot && about(drag.pivot, new THREE.Matrix4().makeRotationAxis(gizmo.axis, drag.angle));
  return new THREE.Matrix4().makeTranslation(drag.displacement);
}

function objectPreview(drag: Drag): THREE.Matrix4 | null {
  const { gizmo } = drag;
  if (!gizmo || !("coordinates" in gizmo) || gizmo.coordinates !== "object" || !gizmo.frame) return null;
  if (gizmo.kind === "grabber") {
    const factor = scaleFactor(gizmo.grabber, drag.ratio);
    const offset = new THREE.Vector3().setFromMatrixPosition(drag.matrix);
    return objectScaleMatrix(drag.matrix, gizmo.frame.pivot, factor, offset);
  }
  if (gizmo.kind === "axis") {
    const scalar = drag.displacement.dot(gizmo.axis);
    const delta = gizmo.frame.moveAxes[gizmo.axisIndex].clone().multiplyScalar(scalar);
    return new THREE.Matrix4().makeTranslation(delta.x, delta.y, delta.z).multiply(drag.matrix);
  }
  return null;
}

function commit(drag: Drag, handlers: EditHandlers): Promise<void> {
  const { gizmo, target } = drag;
  if (gizmo?.kind === "grabber") {
    return handlers.scale(target, scaleFactor(gizmo.grabber, drag.ratio), gizmo.coordinates);
  }
  if (gizmo?.kind === "ring") {
    return handlers.rotate(target, gizmo.axis.toArray().map((component) => component * drag.angle) as Vec3);
  }
  if (gizmo?.kind === "axis" && gizmo.coordinates === "object") {
    const scalar = drag.displacement.dot(gizmo.axis);
    const displacement: Vec3 = [0, 0, 0];
    displacement[gizmo.axisIndex] = scalar;
    return handlers.move(target, displacement, "object");
  }
  return handlers.move(target, drag.displacement.toArray(), "world");
}

/** The grabber's axes scaled by `ratio`, the others kept. */
function scaleFactor(grabber: number, ratio: number): Vec3 {
  const factor: Vec3 = [1, 1, 1];
  for (const axis of grabberAxes(grabber)) factor[axis] = ratio;
  return factor;
}

/** `matrix` about `center`. */
function about(center: THREE.Vector3, matrix: THREE.Matrix4) {
  const back = new THREE.Matrix4().makeTranslation(center.clone().negate());
  return new THREE.Matrix4().makeTranslation(center).multiply(matrix).multiply(back);
}

/** The ray's point on the plane through `origin` normal to `normal`. */
function planePoint(ray: THREE.Ray, origin: THREE.Vector3, normal: THREE.Vector3) {
  return ray.intersectPlane(new THREE.Plane().setFromNormalAndCoplanarPoint(normal, origin), new THREE.Vector3());
}

/** The point of the line through `origin` along unit `axis` closest to the ray. */
function axisPoint(ray: THREE.Ray, origin: THREE.Vector3, axis: THREE.Vector3) {
  const offset = origin.clone().sub(ray.origin);
  const along = axis.dot(ray.direction);
  const denominator = 1 - along * along;
  if (denominator < 1e-9) return null;
  const t = (along * offset.dot(ray.direction) - offset.dot(axis)) / denominator;
  return origin.clone().addScaledVector(axis, t);
}
