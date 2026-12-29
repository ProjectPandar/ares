import type { MeasureFeatureView } from "@ares-slicer/wasm";
import * as THREE from "three";

export type MeasureRay = { origin: [number, number, number]; direction: [number, number, number] };

function vector(value: [number, number, number]): THREE.Vector3 {
  return new THREE.Vector3(value[0], value[1], value[2]);
}

/** `GLGizmoMeasure.cpp:806-850`: the point a feature's gripper selects under the cursor ray. */
export function gripperPoint(
  feature: MeasureFeatureView,
  ray: MeasureRay,
  pixelSize: number,
): [number, number, number] | null {
  const origin = vector(ray.origin);
  const dir = vector(ray.direction).normalize();
  if (feature.type === 1 && feature.p1) return feature.p1;
  if (feature.type === 2 && feature.p1 && feature.p2) {
    const start = vector(feature.p1);
    const end = vector(feature.p2);
    const axis = end.clone().sub(start);
    const length = axis.length();
    if (length <= 0) return feature.p1;
    const along = axis.clone().divideScalar(length);
    const radius = 5 * pixelSize;
    const od = origin.clone().sub(start);
    const rd = dir.dot(along);
    const odAlong = od.dot(along);
    const perpDir = dir.clone().addScaledVector(along, -rd);
    const perpOd = od.clone().addScaledVector(along, -odAlong);
    const a = perpDir.lengthSq();
    const b = 2 * perpDir.dot(perpOd);
    const c = perpOd.lengthSq() - radius * radius;
    const disc = b * b - 4 * a * c;
    if (a > 1e-12 && disc >= 0) {
      const root = Math.sqrt(disc);
      const t1 = (-b - root) / (2 * a);
      const t2 = (-b + root) / (2 * a);
      const t = t1 > 0 ? t1 : t2 > 0 ? t2 : null;
      if (t !== null) {
        const hit = origin.clone().addScaledVector(dir, t);
        const z = Math.max(0, Math.min(length, hit.clone().sub(start).dot(along)));
        return start.clone().addScaledVector(along, z).toArray();
      }
    }
    const closest = origin.clone().addScaledVector(dir, Math.max(0, -od.dot(dir)));
    const z = Math.max(0, Math.min(length, closest.clone().sub(start).dot(along)));
    return start.clone().addScaledVector(along, z).toArray();
  }
  if (feature.type === 4 && feature.p1 && feature.normal && feature.radius !== null) {
    const center = vector(feature.p1);
    const normal = vector(feature.normal).normalize();
    const denom = dir.dot(normal);
    if (Math.abs(denom) < 1e-12) return null;
    const t = center.clone().sub(origin).dot(normal) / denom;
    if (t <= 0) return null;
    const hit = origin.clone().addScaledVector(dir, t);
    const radial = hit.sub(center);
    radial.addScaledVector(normal, -radial.dot(normal));
    if (radial.lengthSq() < 1e-18) return feature.p1;
    return center.clone().addScaledVector(radial.normalize(), feature.radius).toArray();
  }
  if (feature.type === 8 && feature.p1 && feature.normal) {
    const originPoint = vector(feature.p1);
    const normal = vector(feature.normal).normalize();
    const denom = dir.dot(normal);
    if (Math.abs(denom) < 1e-12) return null;
    const t = originPoint.clone().sub(origin).dot(normal) / denom;
    if (t <= 0) return null;
    return origin.clone().addScaledVector(dir, t).toArray();
  }
  return feature.p1;
}
