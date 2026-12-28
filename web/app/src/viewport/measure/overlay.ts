import type { MeasureFeatureView, MeasureState } from "@ares-slicer/wasm";
import * as THREE from "three";

const FIRST = 0x3fbfbf;
const SECOND = 0xbf3fbf;
const HOVER = 0x34d058;

function basis(normal: THREE.Vector3): [THREE.Vector3, THREE.Vector3] {
  const n = normal.clone().normalize();
  const helper = Math.abs(n.z) < 0.9 ? new THREE.Vector3(0, 0, 1) : new THREE.Vector3(1, 0, 0);
  const u = new THREE.Vector3().crossVectors(helper, n).normalize();
  const v = new THREE.Vector3().crossVectors(n, u).normalize();
  return [u, v];
}

function line(points: THREE.Vector3[], color: number): THREE.Line {
  const geometry = new THREE.BufferGeometry().setFromPoints(points);
  const material = new THREE.LineBasicMaterial({ color, depthTest: false, transparent: true, opacity: 0.95 });
  const result = new THREE.Line(geometry, material);
  result.renderOrder = 2;
  return result;
}

function marker(feature: MeasureFeatureView, color: number): THREE.Group {
  const group = new THREE.Group();
  if (!feature.p1) return group;
  const point = new THREE.Vector3(...feature.p1);
  const sphere = (at: THREE.Vector3, radius: number) => {
    const mesh = new THREE.Mesh(
      new THREE.SphereGeometry(radius, 12, 8),
      new THREE.MeshBasicMaterial({ color, depthTest: false }),
    );
    mesh.position.copy(at);
    mesh.renderOrder = 3;
    group.add(mesh);
  };
  if (feature.type === 1) {
    sphere(point, 0.7);
  } else if (feature.type === 2 && feature.p2) {
    const end = new THREE.Vector3(...feature.p2);
    group.add(line([point, end], color));
    sphere(point, 0.35);
    sphere(end, 0.35);
  } else if (feature.type === 4 && feature.normal && feature.radius !== null) {
    const [u, v] = basis(new THREE.Vector3(...feature.normal));
    const points = Array.from({ length: 65 }, (_, i) => {
      const angle = (i / 64) * Math.PI * 2;
      return point
        .clone()
        .addScaledVector(u, Math.cos(angle) * feature.radius!)
        .addScaledVector(v, Math.sin(angle) * feature.radius!);
    });
    group.add(line(points, color));
    sphere(point, 0.35);
  } else if (feature.type === 8 && feature.normal) {
    const normal = new THREE.Vector3(...feature.normal).normalize().multiplyScalar(8);
    group.add(line([point, point.clone().add(normal)], color));
    sphere(point, 0.45);
  }
  return group;
}

/** World-space markers for the hovered feature and both selected features. */
export function buildMeasureOverlay(state: MeasureState, hover: MeasureFeatureView | null): THREE.Group {
  const root = new THREE.Group();
  if (hover) root.add(marker(hover, HOVER));
  state.selection.forEach((feature, index) => {
    if (feature) root.add(marker(feature, index === 0 ? FIRST : SECOND));
  });
  const first = state.selection[0]?.p1;
  const second = state.selection[1]?.p1;
  if (first && second) {
    root.add(line([new THREE.Vector3(...first), new THREE.Vector3(...second)], 0xe0e0e0));
  }
  return root;
}
