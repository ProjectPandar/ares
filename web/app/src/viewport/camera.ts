import * as THREE from "three";
import { isOrthographic, type ViewCamera, viewHalfHeightAtTarget, zoomToMouseShift } from "./viewCamera";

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
  const fixedDistance = 1000;
  const corner = new THREE.Vector3();
  if (isOrthographic(camera)) {
    let minX = Infinity,
      maxX = -Infinity,
      minY = Infinity,
      maxY = -Infinity;
    for (let index = 0; index < 8; index++) {
      corner
        .set(index & 1 ? box.max.x : box.min.x, index & 2 ? box.max.y : box.min.y, index & 4 ? box.max.z : box.min.z)
        .sub(center);
      const x = corner.dot(right);
      const y = corner.dot(up);
      minX = Math.min(minX, x);
      maxX = Math.max(maxX, x);
      minY = Math.min(minY, y);
      maxY = Math.max(maxY, y);
    }
    const dx = (maxX - minX) * margin;
    const dy = (maxY - minY) * margin;
    if (!(dx > 0) || !(dy > 0)) return null;
    const halfHeight = Math.max(dy / 2, dx / (2 * Math.max(camera.aspect, 1e-6)));
    camera.zoom = (camera as ViewCamera).orthoHalfHeight / halfHeight;
    camera.position.copy(center).addScaledVector(forward, -fixedDistance);
    camera.updateProjectionMatrix();
    return center;
  }
  camera.zoom = 1;
  camera.updateProjectionMatrix();
  const tanY = Math.tan(THREE.MathUtils.degToRad(camera.fov / 2));
  const tanX = tanY * camera.aspect;
  let distance = 0;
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
  camera.position.copy(center).addScaledVector(forward, -fixedDistance);
  camera.zoom = fixedDistance / distance;
  camera.updateProjectionMatrix();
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
 * The pivot is `get_camera_orbit_target`; with-target rotation keeps that point on screen and moves
 * the camera target with the camera (`Camera.cpp:440-462`).
 */
export function rotateCameraByDrag(
  camera: THREE.PerspectiveCamera,
  target: THREE.Vector3,
  dx: number,
  dy: number,
  multiplier: number,
  free: boolean,
  pivot?: THREE.Vector3 | null,
  limits = true,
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
    camera.updateMatrixWorld();
    return;
  }
  recoverFromFreeCamera(camera, target);
  const around = pivot ?? target;
  const offset = camera.position.clone().sub(around);
  const distance = offset.length();
  if (distance < 1e-9) return;
  const polar = Math.acos(THREE.MathUtils.clamp(offset.z / distance, -1, 1));
  const nextPolar = limits ? THREE.MathUtils.clamp(polar - rotY, 1e-4, Math.PI - 1e-4) : polar - rotY;
  const deltaZenith = polar - nextPolar;
  camera.updateMatrixWorld();
  const right = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 0).normalize();
  const azimuth = new THREE.Quaternion().setFromAxisAngle(new THREE.Vector3(0, 0, 1), rotX);
  const axis = right.applyQuaternion(azimuth.clone().invert()).normalize();
  const viewRotation = azimuth.multiply(new THREE.Quaternion().setFromAxisAngle(axis, deltaZenith)).invert();
  camera.position.copy(around).add(offset.applyQuaternion(viewRotation));
  camera.quaternion.premultiply(viewRotation).normalize();
  target.sub(around).applyQuaternion(viewRotation).add(around);
  camera.updateMatrixWorld();
}

/**
 * `pan_camera` (`GLCanvas3D.cpp:215-243`): world-units-per-pixel from the projection, scaled by the
 * view-space depth of the anchor (surface point or plate plane point under the pointer). Screen Y
 * grows downward.
 */
export function panCameraByDrag(
  camera: THREE.PerspectiveCamera,
  target: THREE.Vector3,
  dx: number,
  dy: number,
  viewportHeight: number,
  anchor?: THREE.Vector3,
) {
  camera.updateMatrixWorld();
  const forward = camera.getWorldDirection(new THREE.Vector3());
  const depth = isOrthographic(camera) ? 1 : (anchor ?? target).clone().sub(camera.position).dot(forward);
  if (!(depth > 1e-6) || viewportHeight <= 0) return;
  const right = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 0);
  const up = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 1);
  const projection = camera.projectionMatrix.elements;
  const x = Math.abs(projection[0]) * viewportHeight * camera.aspect;
  const y = Math.abs(projection[5]) * viewportHeight;
  if (!(x > 0) || !(y > 0)) return;
  const displacement = up.multiplyScalar((2 * depth * dy) / y).addScaledVector(right, (-2 * depth * dx) / x);
  camera.position.add(displacement);
  target.add(displacement);
  camera.updateMatrixWorld();
}

/** Camera::ZoomUnit (`Camera.cpp:28`). */
const ZOOM_UNIT = 0.1;

/** Wheel notches as `GetWheelRotation() / GetWheelDelta()`: one notch is 1 in pixel, line and page modes. */
export function wheelZoomDelta(event: WheelEvent): number {
  const notch = event.deltaMode === 1 ? 3 : event.deltaMode === 2 ? 1 : 100;
  return -event.deltaY / notch;
}

/**
 * `Camera::calc_tight_frustrum_zs_around` (`Camera.cpp:520-558`): near plane distance from the
 * scene box, front in eye space minus 10 mm, at least a 50 mm range and 100 mm near.
 */
export function tightNearDepth(camera: THREE.PerspectiveCamera, box: THREE.Box3) {
  if (box.isEmpty()) return 100;
  camera.updateMatrixWorld();
  let maxZ = -Infinity;
  let minZ = Infinity;
  const point = new THREE.Vector3();
  for (let index = 0; index < 8; index += 1) {
    point
      .set(index & 1 ? box.max.x : box.min.x, index & 2 ? box.max.y : box.min.y, index & 4 ? box.max.z : box.min.z)
      .applyMatrix4(camera.matrixWorldInverse);
    maxZ = Math.max(maxZ, point.z);
    minZ = Math.min(minZ, point.z);
  }
  let near = -maxZ - 10;
  let far = -minZ + 10;
  if (far - near < 50) {
    const middle = (near + far) / 2;
    near = middle - 25;
    far = middle + 25;
  }
  return Math.max(100, near);
}

/** `Camera::set_zoom` limits (`Camera.hpp:105,187-188`): zoom is pixels/mm at the target plane. */
export function clampCameraZoom(
  camera: THREE.PerspectiveCamera,
  target: THREE.Vector3,
  box: THREE.Box3,
  width: number,
  height: number,
) {
  if (box.isEmpty() || width <= 0 || height <= 0) return;
  camera.updateMatrixWorld();
  const right = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 0);
  const up = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 1);
  const center = box.getCenter(new THREE.Vector3());
  let minX = Infinity;
  let maxX = -Infinity;
  let minY = Infinity;
  let maxY = -Infinity;
  const point = new THREE.Vector3();
  for (let index = 0; index < 8; index += 1) {
    point
      .set(index & 1 ? box.max.x : box.min.x, index & 2 ? box.max.y : box.min.y, index & 4 ? box.max.z : box.min.z)
      .sub(center);
    const x = point.dot(right);
    const y = point.dot(up);
    minX = Math.min(minX, x);
    maxX = Math.max(maxX, x);
    minY = Math.min(minY, y);
    maxY = Math.max(maxY, y);
  }
  const dx = (maxX - minX) * 1.025;
  const dy = (maxY - minY) * 1.025;
  if (!(dx > 0) || !(dy > 0)) return;
  const fit = Math.min(width / dx, height / dy);
  const minZoom = 0.2 * fit;
  const halfHeight = viewHalfHeightAtTarget(camera, target);
  if (!(halfHeight > 0)) return;
  const zoom = height / (2 * halfHeight);
  const clamped = Math.min(250, Math.max(minZoom, zoom));
  if (Math.abs(clamped - zoom) < 1e-9) return;
  camera.zoom *= clamped / zoom;
  camera.updateProjectionMatrix();
}

/**
 * `GLCanvas3D::on_mouse` wheel (`:4647-4665`): reverse direction factor, `Camera::update_zoom`
 * (`Camera.hpp:105`, clamped +-4, ZoomUnit 0.1), zoom toward the mouse by the near-plane shift of
 * the scene box, and `Camera::set_zoom` limits.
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
  nearDepth: number,
  sceneBox: THREE.Box3,
) {
  const signed = (reverse ? -1 : 1) * delta;
  const scale = 1 - Math.max(-4, Math.min(4, signed)) * ZOOM_UNIT;
  if (!(scale > 0)) return;
  camera.updateMatrixWorld();
  if (zoomToMouse) {
    const displacement = zoomToMouseShift(camera, target, canvas, clientX, clientY, nearDepth);
    if (displacement) {
      camera.position.add(displacement);
      target.add(displacement);
      const originZoom = camera.zoom;
      camera.zoom /= scale;
      clampCameraZoom(camera, target, sceneBox, canvas.clientWidth, canvas.clientHeight);
      const ratio = camera.zoom / originZoom;
      camera.position.addScaledVector(displacement, -1 / ratio);
      target.addScaledVector(displacement, -1 / ratio);
    }
  }
  if (!zoomToMouse) {
    camera.zoom /= scale;
    clampCameraZoom(camera, target, sceneBox, canvas.clientWidth, canvas.clientHeight);
  }
  camera.updateProjectionMatrix();
  camera.lookAt(target);
  camera.updateMatrixWorld();
}

/** The camera's world-to-view rotation as last drawn (camera turn / ViewCube). */
export function cameraTurn(camera: THREE.PerspectiveCamera) {
  camera.updateMatrixWorld();
  const e = camera.matrixWorldInverse.elements;
  return [e[0], e[1], e[2], e[4], e[5], e[6], e[8], e[9], e[10]];
}

/** GLCanvas3D::zoom_to_volumes / zoom_to_plate / zoom_to_bed, framing the targets in `box`. */
export function zoomToTarget(
  camera: THREE.PerspectiveCamera,
  controls: { target: THREE.Vector3; update(): void },
  target: ZoomTarget,
  models: THREE.Object3D,
  toolpaths: { boundingBox(): THREE.Box3 | null },
  shape: { polygon: readonly (readonly [number, number])[] },
  origins: readonly (readonly [number, number])[],
  origin: readonly [number, number],
) {
  const box = new THREE.Box3();
  if (target === "objects") {
    box.setFromObject(models);
    const toolpathBox = toolpaths.boundingBox();
    if (toolpathBox) box.union(toolpathBox);
  } else {
    const chosen = target === "plates" ? origins : [origin];
    for (const [ox, oy] of chosen) {
      for (const [x, y] of shape.polygon) box.expandByPoint(new THREE.Vector3(x + ox, y + oy, 0));
    }
  }
  const center = zoomToBox(camera, box, target);
  if (!center) return;
  controls.target.copy(center);
  controls.update();
}

/** Camera::update_zoom: each step scales the zoom by 1 / (1 - 0.1 * delta), delta clamped to ±4. */
export function zoomByStep(
  camera: THREE.PerspectiveCamera,
  controls: { target: THREE.Vector3; update(): void },
  delta: number,
  box: THREE.Box3,
  width: number,
  height: number,
) {
  const target = controls.target;
  const scale = 1 - Math.max(-4, Math.min(4, delta)) * 0.1;
  camera.zoom /= scale;
  clampCameraZoom(camera, target, box, width, height);
  camera.updateProjectionMatrix();
  camera.lookAt(target);
  camera.updateMatrixWorld();
}
