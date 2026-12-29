import * as THREE from "three";

/** Camera::select_view directions; "plate" is the topfront view of GLCanvas3D key 0. */
export type ViewPreset = "iso" | "top" | "bottom" | "front" | "rear" | "left" | "right" | "plate";

/**
 * GLCanvas3D::Default*MarginFactor: objects/plate 1.25, bed 2.0. "plate" and "bed" frame the current
 * plate (`m_bed` sits on it), "plates" every plate (zoom_to_plate(REQUIRES_ZOOM_TO_ALL_PLATE)).
 */
export type ZoomTarget = "objects" | "plate" | "bed" | "plates";
const MARGIN: Record<ZoomTarget, number> = { objects: 1.25, plate: 1.25, bed: 2, plates: 1.25 };

// Eye offsets from the target. Camera.up stays +Z for OrbitControls, so the
// top/bottom eyes lean towards -Y to keep Orca's +Y / -Y screen-up.
const EYE: Record<ViewPreset, THREE.Vector3> = {
  // set_default_orientation: zenit 45°, azimuth 45°.
  iso: new THREE.Vector3(-0.5, -0.5, Math.SQRT1_2),
  top: new THREE.Vector3(0, -1e-4, 1),
  bottom: new THREE.Vector3(0, -1e-4, -1),
  front: new THREE.Vector3(0, -1, 0),
  rear: new THREE.Vector3(0, 1, 0),
  left: new THREE.Vector3(-1, 0, 0),
  right: new THREE.Vector3(1, 0, 0),
  plate: new THREE.Vector3(0, -Math.SQRT1_2, Math.SQRT1_2),
};

/** Moves the camera to `preset` around `target`, keeping its distance. */
export function selectView(camera: THREE.PerspectiveCamera, target: THREE.Vector3, preset: ViewPreset) {
  const distance = camera.position.distanceTo(target);
  camera.position.copy(target).addScaledVector(EYE[preset].clone().normalize(), distance);
  camera.lookAt(target);
}

/**
 * Camera::zoom_to_box: frames the box centre so every corner, scaled by the
 * margin around the centre, fits the view. Orca sizes an orthographic-like
 * extent on the camera plane; with this perspective camera each corner's depth
 * is included so near corners do not leave the frame. Returns the new target.
 */
export function zoomToBox(camera: THREE.PerspectiveCamera, box: THREE.Box3, target: ZoomTarget): THREE.Vector3 | null {
  const size = box.getSize(new THREE.Vector3());
  if (box.isEmpty() || Math.max(size.x, size.y, size.z) === 0) return null;
  const center = box.getCenter(new THREE.Vector3());
  camera.updateMatrixWorld();
  const right = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 0);
  const up = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 1);
  const forward = camera.getWorldDirection(new THREE.Vector3());
  const margin = MARGIN[target];
  const tanY = Math.tan(THREE.MathUtils.degToRad(camera.fov / 2));
  const tanX = tanY * camera.aspect;
  let distance = 0;
  const corner = new THREE.Vector3();
  for (let index = 0; index < 8; index++) {
    corner
      .set(index & 1 ? box.max.x : box.min.x, index & 2 ? box.max.y : box.min.y, index & 4 ? box.max.z : box.min.z)
      .sub(center);
    // Corner at depth `z` behind the target needs (distance + z) * tan >= extent.
    const depth = corner.dot(forward) * margin;
    distance = Math.max(
      distance,
      (Math.abs(corner.dot(right)) * margin) / tanX - depth,
      (Math.abs(corner.dot(up)) * margin) / tanY - depth,
    );
  }
  camera.position.copy(center).addScaledVector(forward, -distance);
  return center;
}

/**
 * Camera::rotate_on_sphere: turns the eye around `target` by `azimuth` about +Z and `zenith` towards
 * it (radians), the zenith kept off the poles like OrbitControls' polar limits.
 */
export function rotateOnSphere(
  camera: THREE.PerspectiveCamera,
  target: THREE.Vector3,
  azimuth: number,
  zenith: number,
) {
  const offset = camera.position.clone().sub(target);
  const distance = offset.length();
  const turned = Math.atan2(offset.y, offset.x) + azimuth;
  const polar = THREE.MathUtils.clamp(Math.acos(offset.z / distance) + zenith, 1e-4, Math.PI - 1e-4);
  camera.position
    .set(Math.sin(polar) * Math.cos(turned), Math.sin(polar) * Math.sin(turned), Math.cos(polar))
    .multiplyScalar(distance)
    .add(target);
  camera.lookAt(target);
}

/** GLCanvas3D.cpp:193: camera orbit drag turns 0.8 degrees per pixel. */
const TRACKBALL_SIZE_DEGREES = 0.8;

/** Camera::recover_from_free_camera (`Camera.hpp:177-180`): make the right vector parallel to XY. */
export function recoverFromFreeCamera(camera: THREE.PerspectiveCamera, target: THREE.Vector3) {
  camera.updateMatrixWorld();
  const right = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 0);
  if (Math.abs(right.z) > 1e-6) {
    camera.up.set(0, 0, 1);
    camera.lookAt(target);
    camera.updateMatrixWorld();
  }
}

/**
 * `GLCanvas3D::on_mouse` rotate (`:5395-5426`) with `Camera::rotate_on_sphere` or
 * `Camera::rotate_local_around_target` (`Camera.cpp:440-462,498-509`): 0.8 degrees per pixel times
 * the orbit multiplier; free camera rotates about the view's local right/up axes (permitting roll).
 */
export function rotateCameraByDrag(
  camera: THREE.PerspectiveCamera,
  target: THREE.Vector3,
  dx: number,
  dy: number,
  multiplier: number,
  free: boolean,
) {
  const rotX = THREE.MathUtils.degToRad(dx * TRACKBALL_SIZE_DEGREES) * multiplier;
  const rotY = THREE.MathUtils.degToRad(dy * TRACKBALL_SIZE_DEGREES) * multiplier;
  if (free) {
    const local = new THREE.Vector3(rotY, rotX, 0);
    const angle = local.length();
    if (angle < 1e-12) return;
    local.normalize();
    camera.updateMatrixWorld();
    const right = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 0);
    const up = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 1);
    const axis = right.multiplyScalar(local.x).addScaledVector(up, local.y).normalize();
    const turn = new THREE.Quaternion().setFromAxisAngle(axis, -angle);
    camera.position.sub(target).applyQuaternion(turn).add(target);
    camera.up.applyQuaternion(turn).normalize();
    camera.lookAt(target);
  } else {
    recoverFromFreeCamera(camera, target);
    rotateOnSphere(camera, target, -rotX, -rotY);
  }
  camera.updateMatrixWorld();
}

/**
 * `pan_camera` (`GLCanvas3D.cpp:215-243`): world-units-per-pixel from the projection, scaled by the
 * view-space depth of the anchor (the orbit target here). Screen Y grows downward.
 */
export function panCameraByDrag(
  camera: THREE.PerspectiveCamera,
  target: THREE.Vector3,
  dx: number,
  dy: number,
  viewportHeight: number,
) {
  camera.updateMatrixWorld();
  const forward = camera.getWorldDirection(new THREE.Vector3());
  const depth = target.clone().sub(camera.position).dot(forward);
  if (!(depth > 1e-6) || viewportHeight <= 0) return;
  const right = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 0);
  const up = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 1);
  const tanY = Math.tan(THREE.MathUtils.degToRad(camera.fov / 2));
  const projection = viewportHeight / tanY;
  const displacement = up
    .multiplyScalar((2 * depth * dy) / projection)
    .addScaledVector(right, (-2 * depth * dx) / projection);
  camera.position.add(displacement);
  target.add(displacement);
  camera.updateMatrixWorld();
}

/** Camera::ZoomUnit (`Camera.cpp:28`). */
const ZOOM_UNIT = 0.1;

/** Wheel notches as `GetWheelRotation() / GetWheelDelta()`: up (deltaY < 0) is positive zoom-in. */
export function wheelZoomDelta(event: WheelEvent): number {
  let pixels = event.deltaY;
  if (event.deltaMode === 1) pixels *= 3;
  else if (event.deltaMode === 2) pixels *= 120;
  return -pixels / 100;
}

/**
 * `GLCanvas3D::on_mouse` wheel (`:4647-4665`): reverse direction factor, `Camera::update_zoom`
 * (`Camera.hpp:105`, clamped +-4, ZoomUnit 0.1), and zoom toward the mouse by shifting the
 * camera and target by the near-plane displacement before and after the scale change.
 */
export function zoomCameraByWheel(
  camera: THREE.PerspectiveCamera,
  target: THREE.Vector3,
  delta: number,
  reverse: boolean,
  zoomToMouse: boolean,
  canvas: HTMLCanvasElement,
  clientX: number,
  clientY: number,
) {
  const signed = (reverse ? -1 : 1) * delta;
  const scale = 1 - Math.max(-4, Math.min(4, signed)) * ZOOM_UNIT;
  if (!(scale > 0)) return;
  camera.updateMatrixWorld();
  if (zoomToMouse) {
    const rect = canvas.getBoundingClientRect();
    if (rect.width > 0 && rect.height > 0) {
      const ndcX = ((clientX - rect.left) / rect.width) * 2 - 1;
      const ndcY = -(((clientY - rect.top) / rect.height) * 2 - 1);
      const mouseNear = new THREE.Vector3(ndcX, ndcY, -1).unproject(camera);
      const centerNear = new THREE.Vector3(0, 0, -1).unproject(camera);
      const displacement = mouseNear.sub(centerNear).multiplyScalar(1 - scale);
      camera.position.add(displacement);
      target.add(displacement);
    }
  }
  camera.position.sub(target).multiplyScalar(scale).add(target);
  camera.lookAt(target);
  camera.updateMatrixWorld();
}
