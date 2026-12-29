import type { MeasureFeatureView, MeasureState, Vec3 } from "@ares-slicer/wasm";
import * as THREE from "three";
import type { Viewport } from "../Viewport";

const FIRST = 0x3fbfbf;
const SECOND = 0xbf3fbf;
const HOVER = 0x34d058;
const DIMENSION = 0xe8e8e8;

type MaybeViewport = Viewport | null;

function vec(value: readonly number[]) {
  return new THREE.Vector3(value[0], value[1], value[2]);
}

function pixel(viewport: MaybeViewport, point: THREE.Vector3): number {
  return viewport ? viewport.measurePixelSize(point.toArray()) : 0.2;
}

function line(points: THREE.Vector3[], color: number, opacity = 1): THREE.Line {
  const material = new THREE.LineBasicMaterial({
    color,
    depthTest: false,
    transparent: opacity < 1,
    opacity,
  });
  const result = new THREE.Line(new THREE.BufferGeometry().setFromPoints(points), material);
  result.renderOrder = 3;
  return result;
}

function sphere(at: THREE.Vector3, radius: number, color: number): THREE.Mesh {
  const mesh = new THREE.Mesh(
    new THREE.SphereGeometry(radius, 16, 10),
    new THREE.MeshBasicMaterial({ color, depthTest: false }),
  );
  mesh.position.copy(at);
  mesh.renderOrder = 5;
  return mesh;
}

function cylinder(from: THREE.Vector3, to: THREE.Vector3, radius: number, color: number): THREE.Mesh {
  const direction = to.clone().sub(from);
  const length = direction.length();
  if (length <= 0) return sphere(from, radius, color);
  const mesh = new THREE.Mesh(
    new THREE.CylinderGeometry(radius, radius, length, 16),
    new THREE.MeshBasicMaterial({ color, depthTest: false }),
  );
  mesh.position.copy(from).addScaledVector(direction, 0.5);
  mesh.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), direction.normalize());
  mesh.renderOrder = 4;
  return mesh;
}

function torus(center: THREE.Vector3, radius: number, normal: THREE.Vector3, tube: number, color: number): THREE.Mesh {
  const mesh = new THREE.Mesh(
    new THREE.TorusGeometry(radius, tube, 8, 64),
    new THREE.MeshBasicMaterial({ color, depthTest: false }),
  );
  mesh.position.copy(center);
  mesh.quaternion.setFromUnitVectors(new THREE.Vector3(0, 0, 1), normal.clone().normalize());
  mesh.renderOrder = 4;
  return mesh;
}

function planeFill(feature: MeasureFeatureView, color: number): THREE.Mesh | null {
  const loops = feature.outline;
  if (!loops?.length || !feature.p1) return null;
  const positions: number[] = [];
  for (const loop of loops) {
    if (loop.length < 3) continue;
    const origin = vec(loop[0]);
    for (let i = 1; i + 1 < loop.length; i++) {
      const b = vec(loop[i]);
      const c = vec(loop[i + 1]);
      positions.push(origin.x, origin.y, origin.z, b.x, b.y, b.z, c.x, c.y, c.z);
    }
  }
  if (!positions.length) return null;
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(positions, 3));
  const mesh = new THREE.Mesh(
    geometry,
    new THREE.MeshBasicMaterial({
      color,
      transparent: true,
      opacity: 0.28,
      side: THREE.DoubleSide,
      depthTest: false,
      depthWrite: false,
    }),
  );
  mesh.renderOrder = 2;
  return mesh;
}

function marker(feature: MeasureFeatureView, color: number, viewport: MaybeViewport): THREE.Group {
  const group = new THREE.Group();
  if (feature.isCenter && feature.sourceFeature) {
    group.add(marker(feature.sourceFeature, color, viewport));
  }
  if (!feature.p1) return group;
  const point = vec(feature.p1);
  const size = pixel(viewport, point);
  if (feature.type === 1) {
    group.add(sphere(point, 7.5 * size, color));
  } else if (feature.type === 2 && feature.p2) {
    const end = vec(feature.p2);
    group.add(cylinder(point, end, 5 * size, color));
    if (feature.p3) group.add(sphere(vec(feature.p3), 7.5 * size, color));
    if (feature.center) group.add(sphere(vec(feature.center), 7.5 * size, color));
  } else if (feature.type === 4 && feature.normal && feature.radius !== null) {
    group.add(torus(point, feature.radius, vec(feature.normal), 5 * size, color));
    if (feature.center) group.add(sphere(vec(feature.center), 7.5 * size, color));
  } else if (feature.type === 8 && feature.normal) {
    const fill = planeFill(feature, color);
    if (fill) group.add(fill);
    const normal = vec(feature.normal).normalize();
    const [u, v] = (() => {
      const helper = Math.abs(normal.z) < 0.9 ? new THREE.Vector3(0, 0, 1) : new THREE.Vector3(1, 0, 0);
      const a = new THREE.Vector3().crossVectors(helper, normal).normalize();
      return [a, new THREE.Vector3().crossVectors(normal, a).normalize()];
    })();
    group.add(
      line([point.clone().addScaledVector(u, -20 * size), point.clone().addScaledVector(u, 20 * size)], color),
      line([point.clone().addScaledVector(v, -20 * size), point.clone().addScaledVector(v, 20 * size)], color),
    );
  }
  return group;
}

function arrow(at: THREE.Vector3, direction: THREE.Vector3, size: number): THREE.Mesh {
  const mesh = new THREE.Mesh(
    new THREE.ConeGeometry(4.5 * size, 14 * size, 12),
    new THREE.MeshBasicMaterial({ color: DIMENSION, depthTest: false }),
  );
  mesh.position.copy(at);
  mesh.quaternion.setFromUnitVectors(new THREE.Vector3(0, 1, 0), direction.clone().normalize());
  mesh.renderOrder = 6;
  return mesh;
}

function dimensionLine(from: THREE.Vector3, to: THREE.Vector3, viewport: MaybeViewport, color: number): THREE.Group {
  const group = new THREE.Group();
  const direction = to.clone().sub(from);
  if (direction.lengthSq() < 1e-18) return group;
  const size = pixel(viewport, from.clone().add(to).multiplyScalar(0.5));
  group.add(line([from, to], color));
  const unit = direction.clone().normalize();
  group.add(arrow(from, unit, size), arrow(to, unit.clone().negate(), size));
  return group;
}

function angleArc(
  state: MeasureState,
  viewport: MaybeViewport,
): { group: THREE.Group; midpoint: THREE.Vector3 | null } {
  const angle = state.dimension.angle;
  const group = new THREE.Group();
  if (!angle) return { group, midpoint: null };
  const center = vec(angle.center);
  const d1 = vec(angle.e1[1]).sub(vec(angle.e1[0])).normalize();
  const d2 = vec(angle.e2[1]).sub(vec(angle.e2[0])).normalize();
  let normal = new THREE.Vector3().crossVectors(d1, d2);
  if (normal.lengthSq() < 1e-12) return { group, midpoint: null };
  normal.normalize();
  const v = new THREE.Vector3().crossVectors(normal, d1).normalize();
  const radius = Math.max(angle.radius, 1e-6);
  const steps = 64;
  const points: THREE.Vector3[] = [];
  for (let i = 0; i <= steps; i++) {
    const theta = (angle.radians * i) / steps;
    points.push(
      center
        .clone()
        .addScaledVector(d1, Math.cos(theta) * radius)
        .addScaledVector(v, Math.sin(theta) * radius),
    );
  }
  const size = pixel(viewport, center);
  group.add(line(points, DIMENSION));
  group.add(arrow(points[0], v.clone().negate(), size), arrow(points[points.length - 1], v.clone(), size));
  const mid = center
    .clone()
    .addScaledVector(d1, Math.cos(angle.radians / 2) * radius)
    .addScaledVector(v, Math.sin(angle.radians / 2) * radius);
  return { group, midpoint: mid };
}

export interface MeasureLabel {
  key: string;
  position: [number, number, number];
  text: string;
  edit: boolean;
  value?: number;
}

export function measureLabels(state: MeasureState): MeasureLabel[] {
  const labels: MeasureLabel[] = [];
  const distance = state.dimension.distance;
  if (distance) {
    labels.push({
      key: "distance",
      position: [
        (distance.from[0] + distance.to[0]) / 2,
        (distance.from[1] + distance.to[1]) / 2,
        (distance.from[2] + distance.to[2]) / 2,
      ],
      text: distance.label,
      edit: distance.canEditScale,
      value: distance.value,
    });
  }
  const angle = state.dimension.angle;
  if (angle) {
    const center = vec(angle.center);
    const d1 = vec(angle.e1[1]).sub(vec(angle.e1[0])).normalize();
    const d2 = vec(angle.e2[1]).sub(vec(angle.e2[0])).normalize();
    const normal = new THREE.Vector3().crossVectors(d1, d2);
    if (normal.lengthSq() > 1e-12) {
      normal.normalize();
      const v = new THREE.Vector3().crossVectors(normal, d1).normalize();
      const mid = center
        .clone()
        .addScaledVector(d1, Math.cos(angle.radians / 2) * angle.radius)
        .addScaledVector(v, Math.sin(angle.radians / 2) * angle.radius);
      labels.push({ key: "angle", position: mid.toArray(), text: angle.label, edit: false });
    }
  }
  return labels;
}

/** Screen-pixel markers, dimension lines and dimension labels of the Measure tool. */
export function buildMeasureOverlay(
  state: MeasureState,
  hover: MeasureFeatureView | null,
  hoverPoint: Vec3 | null,
  hoveredCenter: number | null,
  viewport: MaybeViewport,
): THREE.Group {
  const root = new THREE.Group();
  if (hover) root.add(marker(hover, HOVER, viewport));
  if (hoverPoint) {
    const point = vec(hoverPoint);
    root.add(sphere(point, 7.5 * pixel(viewport, point), HOVER));
  }
  state.selection.forEach((feature, index) => {
    if (!feature) return;
    const color = index === 0 ? FIRST : SECOND;
    root.add(marker(feature, color, viewport));
    if (hoveredCenter === index && feature.center) {
      const point = vec(feature.center);
      root.add(sphere(point, 9 * pixel(viewport, point), HOVER));
    }
  });
  const distance = state.dimension.distance;
  if (distance) root.add(dimensionLine(vec(distance.from), vec(distance.to), viewport, DIMENSION));
  const xyz = state.dimension.xyz;
  if (xyz && distance) {
    const start = vec(distance.from);
    const x = start.clone().add(new THREE.Vector3(xyz[0], 0, 0));
    const y = x.clone().add(new THREE.Vector3(0, xyz[1], 0));
    const z = y.clone().add(new THREE.Vector3(0, 0, xyz[2]));
    if (Math.abs(xyz[0]) > 1e-9) root.add(line([start, x], 0xe05050));
    if (Math.abs(xyz[1]) > 1e-9) root.add(line([x, y], 0x50c050));
    if (Math.abs(xyz[2]) > 1e-9) root.add(line([y, z], 0x5080e0));
  }
  root.add(angleArc(state, viewport).group);
  return root;
}
