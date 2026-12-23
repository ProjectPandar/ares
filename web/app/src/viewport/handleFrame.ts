import type { InstanceFrame } from "@ares-slicer/wasm";
import * as THREE from "three";

/** World centre, half sizes and orthonormal axes of a handle box (`get_bounding_box_in_current_reference_system`). */
export type GizmoFrame = {
  center: THREE.Vector3;
  half: THREE.Vector3;
  axes: [THREE.Vector3, THREE.Vector3, THREE.Vector3];
};

/** The Object frame used for gizmo placement and Object drag release/preview. */
export type HandleFrame = {
  center: THREE.Vector3;
  pivot: THREE.Vector3;
  size: THREE.Vector3;
  axes: [THREE.Vector3, THREE.Vector3, THREE.Vector3];
  moveAxes: [THREE.Vector3, THREE.Vector3, THREE.Vector3];
};

const vec = ([x, y, z]: readonly [number, number, number]) => new THREE.Vector3(x, y, z);

/** The frame query result in Three.js vectors. */
export function handleFrame(frame: InstanceFrame): HandleFrame {
  return {
    center: vec(frame.center),
    pivot: vec(frame.pivot),
    size: vec(frame.size),
    axes: frame.axes.map(vec) as HandleFrame["axes"],
    moveAxes: frame.moveAxes.map(vec) as HandleFrame["moveAxes"],
  };
}

/** A world-axis-aligned frame from the selection's box. */
export function boxFrame(box: THREE.Box3): GizmoFrame {
  const center = box.getCenter(new THREE.Vector3());
  const half = box.getSize(new THREE.Vector3()).multiplyScalar(0.5);
  return {
    center,
    half,
    axes: [new THREE.Vector3(1, 0, 0), new THREE.Vector3(0, 1, 0), new THREE.Vector3(0, 0, 1)],
  };
}

/** The oriented box frame for gizmo placement. */
export function handleGizmoFrame(frame: HandleFrame, delta: THREE.Vector3): GizmoFrame {
  return {
    center: frame.center.clone().add(delta),
    half: frame.size.clone().multiplyScalar(0.5),
    axes: frame.axes,
  };
}

/**
 * The Object handle frame of `group` previewed at its current matrix: centre and size from
 * projecting every transformed volume vertex onto the cached `axes`, as
 * `Selection::get_bounding_box_in_current_reference_system` (`Selection.cpp:1159-1176`) does.
 * The pivot stays the drag cache's dragging centre (`Selection::setup_cache`), and the axes stay
 * the object's axes; projecting vertices also gives the right box for a skewed linear part.
 */
export function previewHandleFrame(group: THREE.Object3D, frame: HandleFrame): HandleFrame {
  const min: [number, number, number] = [Infinity, Infinity, Infinity];
  const max: [number, number, number] = [-Infinity, -Infinity, -Infinity];
  const point = new THREE.Vector3();
  group.updateWorldMatrix(true, true);
  group.traverse((node) => {
    if (!(node instanceof THREE.Mesh)) return;
    const positions = node.geometry.getAttribute("position") as THREE.BufferAttribute;
    for (let i = 0; i < positions.count; i++) {
      point.fromBufferAttribute(positions, i).applyMatrix4(node.matrixWorld);
      frame.axes.forEach((axis, index) => {
        const value = point.dot(axis);
        if (value < min[index]) min[index] = value;
        if (value > max[index]) max[index] = value;
      });
    }
  });
  const center = new THREE.Vector3()
    .addScaledVector(frame.axes[0], (min[0] + max[0]) / 2)
    .addScaledVector(frame.axes[1], (min[1] + max[1]) / 2)
    .addScaledVector(frame.axes[2], (min[2] + max[2]) / 2);
  return { ...frame, center, size: new THREE.Vector3(max[0] - min[0], max[1] - min[1], max[2] - min[2]) };
}

/**
 * `Selection::scale_and_translate` relative Instance (`Selection.cpp:1655-1663`):
 * `T(pivot) * M_linear * diag(factor) * T(-local_pivot)`, with
 * `local_pivot = M_linear^-1 * (pivot - offset)`.
 */
export function objectScaleMatrix(
  old: THREE.Matrix4,
  pivot: THREE.Vector3,
  factor: readonly [number, number, number],
  offset: THREE.Vector3,
): THREE.Matrix4 {
  const linear = old.clone();
  linear.setPosition(0, 0, 0);
  const localPivot = new THREE.Vector3().subVectors(pivot, offset).applyMatrix4(linear.clone().invert());
  const scale = new THREE.Matrix4().makeScale(factor[0], factor[1], factor[2]);
  const back = new THREE.Matrix4().makeTranslation(-localPivot.x, -localPivot.y, -localPivot.z);
  return new THREE.Matrix4().makeTranslation(pivot.x, pivot.y, pivot.z).multiply(linear).multiply(scale).multiply(back);
}
