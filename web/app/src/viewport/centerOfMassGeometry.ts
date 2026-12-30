import * as THREE from "three";

/** `marker_radii` (`GLCanvas3D.cpp:1027`): plate, object, support, body in screen pixels. */
export const MARKER_RADII = [9, 7, 6, 5] as const;

/** `marker_radii` in CSS pixels (`GLCanvas3D.cpp:1027`). */
export function markerRadius(kind: number): number {
  return MARKER_RADII[kind];
}

/** `CameraUtils::project` of a world point into CSS pixels local to the canvas. */
export function projectPoint(
  camera: THREE.PerspectiveCamera,
  point: readonly [number, number, number],
  width: number,
  height: number,
): [number, number] {
  const projected = new THREE.Vector3(point[0], point[1], point[2]).project(camera);
  return [(projected.x * 0.5 + 0.5) * width, (0.5 - projected.y * 0.5) * height];
}

/** World units of one CSS pixel on the plane through `point` (`Camera.cpp:292-331`). */
export function worldPerPixel(camera: THREE.PerspectiveCamera, point: THREE.Vector3, height: number): number {
  const depth = point.clone().sub(camera.position).dot(camera.getWorldDirection(new THREE.Vector3()));
  const visible = (2 * Math.max(depth, camera.near) * Math.tan(THREE.MathUtils.degToRad(camera.fov) / 2)) / camera.zoom;
  return visible / Math.max(height, 1);
}

/** The camera's right axis in world space (`Camera::get_dir_right`). */
export function cameraRight(camera: THREE.Camera): THREE.Vector3 {
  return new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 0).normalize();
}

/** The projected screen radius (`CameraUtils::project` of centre and centre + radius * right). */
export function projectedRadius(
  camera: THREE.PerspectiveCamera,
  center: readonly [number, number, number],
  kind: number,
  width: number,
  height: number,
  target: THREE.Vector3,
): number {
  const right = cameraRight(camera);
  const world = worldPerPixel(camera, target, height) * markerRadius(kind);
  const end: [number, number, number] = [
    center[0] + right.x * world,
    center[1] + right.y * world,
    center[2] + right.z * world,
  ];
  const a = projectPoint(camera, center, width, height);
  const b = projectPoint(camera, end, width, height);
  return Math.hypot(b[0] - a[0], b[1] - a[1]);
}
