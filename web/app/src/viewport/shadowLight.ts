import * as THREE from "three";

/** `GLCanvas3D.cpp:8681`: fixed world light for Static shadows. */
export const STATIC_LIGHT_DIR = new THREE.Vector3(-0.4, -0.6, 1.0).normalize();
/** `GLCanvas3D.cpp:9367`: eye-space top light used by Orbit shadows. */
export const LIGHT_TOP_DIR = new THREE.Vector3(-0.4574957, 0.4574957, 0.7624929).normalize();

export type ShadowMode = "off" | "static" | "orbit";

/** `_static_light_dir_eye` (`GLCanvas3D.cpp:8683-8689`): world light in eye space. */
export function staticLightDirEye(camera: THREE.Camera): THREE.Vector3 {
  const viewRot = new THREE.Matrix3().setFromMatrix4(camera.matrixWorldInverse);
  return STATIC_LIGHT_DIR.clone().applyMatrix3(viewRot).normalize();
}

/** `_render_shadows` light direction: fixed world light or the eye light rotated to world. */
export function shadowLightDirection(camera: THREE.Camera, mode: Exclude<ShadowMode, "off">): THREE.Vector3 {
  if (mode === "static") return STATIC_LIGHT_DIR.clone();
  const viewRot = new THREE.Matrix3().setFromMatrix4(camera.matrixWorldInverse).transpose();
  return LIGHT_TOP_DIR.clone().applyMatrix3(viewRot).normalize();
}

export interface ShadowLight {
  lightVP: THREE.Matrix4;
  lightView: THREE.Matrix4;
  lightProjection: THREE.Matrix4;
  lightWorld: THREE.Matrix4;
  plateBounds: THREE.Vector4;
  eye: THREE.Vector3;
}

/**
 * The orthographic light frustum of `GLCanvas3D.cpp:9403-9489`: encloses the caster AABB and its
 * z = 0 shadow reach clamped to the plate, with 2% xy padding and a 1-unit minimum.
 */
export function computeShadowLight(
  dirToLight: THREE.Vector3,
  casterBox: THREE.Box3,
  plateBox: THREE.Box3,
): ShadowLight | null {
  if (casterBox.isEmpty()) return null;
  const z = dirToLight.clone().normalize();
  const up = Math.abs(z.z) > 0.99 ? new THREE.Vector3(0, 1, 0) : new THREE.Vector3(0, 0, 1);
  const x = up.clone().cross(z).normalize();
  const y = z.clone().cross(x).normalize();
  const rayDir = z.clone().negate();

  const lmin = new THREE.Vector3(Infinity, Infinity, Infinity);
  const lmax = new THREE.Vector3(-Infinity, -Infinity, -Infinity);
  const reachMin = new THREE.Vector2(Infinity, Infinity);
  const reachMax = new THREE.Vector2(-Infinity, -Infinity);
  const enclose = (point: THREE.Vector3) => {
    lmin.x = Math.min(lmin.x, point.dot(x));
    lmin.y = Math.min(lmin.y, point.dot(y));
    lmin.z = Math.min(lmin.z, point.dot(z));
    lmax.x = Math.max(lmax.x, point.dot(x));
    lmax.y = Math.max(lmax.y, point.dot(y));
    lmax.z = Math.max(lmax.z, point.dot(z));
  };
  const reach = (point: THREE.Vector3) => {
    reachMin.x = Math.min(reachMin.x, point.x);
    reachMin.y = Math.min(reachMin.y, point.y);
    reachMax.x = Math.max(reachMax.x, point.x);
    reachMax.y = Math.max(reachMax.y, point.y);
  };
  const corner = new THREE.Vector3();
  for (let index = 0; index < 8; index++) {
    corner.set(
      index & 1 ? casterBox.max.x : casterBox.min.x,
      index & 2 ? casterBox.max.y : casterBox.min.y,
      index & 4 ? casterBox.max.z : casterBox.min.z,
    );
    enclose(corner);
    reach(corner);
    if (rayDir.z < -1e-6) {
      const t = -corner.z / rayDir.z;
      const shadow = corner.clone().addScaledVector(rayDir, t);
      shadow.x = Math.min(Math.max(shadow.x, plateBox.min.x), plateBox.max.x);
      shadow.y = Math.min(Math.max(shadow.y, plateBox.min.y), plateBox.max.y);
      shadow.z = 0;
      enclose(shadow);
      reach(shadow);
    }
  }

  const range = lmax.z - lmin.z;
  const margin = Math.max(1.0, 0.05 * range);
  const cx = 0.5 * (lmin.x + lmax.x);
  const cy = 0.5 * (lmin.y + lmax.y);
  const eye = x
    .clone()
    .multiplyScalar(cx)
    .addScaledVector(y, cy)
    .addScaledVector(z, lmax.z + margin);
  const lightView = new THREE.Matrix4().set(
    x.x,
    x.y,
    x.z,
    -x.dot(eye),
    y.x,
    y.y,
    y.z,
    -y.dot(eye),
    z.x,
    z.y,
    z.z,
    -z.dot(eye),
    0,
    0,
    0,
    1,
  );
  const halfX = Math.max(0.5 * (lmax.x - lmin.x), 1.0) * 1.02;
  const halfY = Math.max(0.5 * (lmax.y - lmin.y), 1.0) * 1.02;
  const nearZ = margin * 0.5;
  const farZ = range + margin * 1.5;
  const lightProjection = new THREE.Matrix4().set(
    1 / halfX,
    0,
    0,
    0,
    0,
    1 / halfY,
    0,
    0,
    0,
    0,
    -2 / (farZ - nearZ),
    -(farZ + nearZ) / (farZ - nearZ),
    0,
    0,
    0,
    1,
  );
  const reachMargin = (3.0 * 2.0 * Math.max(halfX, halfY)) / 2048 / Math.max(0.1, Math.abs(z.z));
  const plateBounds = new THREE.Vector4(
    reachMin.x - reachMargin,
    reachMin.y - reachMargin,
    reachMax.x + reachMargin,
    reachMax.y + reachMargin,
  );
  return {
    lightVP: lightProjection.clone().multiply(lightView),
    lightView,
    lightProjection,
    lightWorld: new THREE.Matrix4().makeBasis(x, y, z).setPosition(eye),
    plateBounds,
    eye,
  };
}
