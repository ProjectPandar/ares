import type { CoordinateType, Scene } from "@ares-slicer/wasm";
import * as THREE from "three";
import { LineMaterial } from "three/addons/lines/LineMaterial.js";
import { LineSegments2 } from "three/addons/lines/LineSegments2.js";
import { LineSegmentsGeometry } from "three/addons/lines/LineSegmentsGeometry.js";
import type { SelectionKey } from "../state/selectionTransform";
import type { SelectionMode } from "../state/selectionMode";
import { hullWorldPoints } from "./hullPoints";

type Box = { min: THREE.Vector3; max: THREE.Vector3 };

function meshFor(models: THREE.Group, key: SelectionKey) {
  const [object, volume, instance] = key;
  for (const group of models.children) {
    const ref = group.userData.ref as { object?: number; instance?: number } | undefined;
    if (ref?.object !== object || ref.instance !== instance) continue;
    for (const child of group.children) {
      if (child instanceof THREE.Mesh && child.userData.volumeIndex === volume && child.name !== "paint-overlay")
        return child;
    }
  }
  return undefined;
}

function corners(box: Box): THREE.Vector3[] {
  const result: THREE.Vector3[] = [];
  for (let index = 0; index < 8; index += 1)
    result.push(
      new THREE.Vector3(
        index & 1 ? box.max.x : box.min.x,
        index & 2 ? box.max.y : box.min.y,
        index & 4 ? box.max.z : box.min.z,
      ),
    );
  return result;
}

function hullCorners(mesh: THREE.Mesh): THREE.Vector3[] {
  return hullWorldPoints(mesh);
}

function instanceAxes(models: THREE.Group, key: SelectionKey): [THREE.Vector3, THREE.Vector3, THREE.Vector3] {
  const [object, , instance] = key;
  const group = models.children.find(
    (node) =>
      (node.userData.ref as { object?: number; instance?: number } | undefined)?.object === object &&
      (node.userData.ref as { instance?: number } | undefined)?.instance === instance,
  );
  group?.updateWorldMatrix(true, false);
  if (!group) return [new THREE.Vector3(1, 0, 0), new THREE.Vector3(0, 1, 0), new THREE.Vector3(0, 0, 1)];
  const axes = [0, 1, 2].map((axis) => new THREE.Vector3().setFromMatrixColumn(group.matrixWorld, axis).normalize());
  return axes as [THREE.Vector3, THREE.Vector3, THREE.Vector3];
}

function orientedBox(
  models: THREE.Group,
  keys: readonly SelectionKey[],
  coordinates: CoordinateType,
): { box: Box; matrix: THREE.Matrix4 } | null {
  const selected: THREE.Mesh[] = [];
  const points: THREE.Vector3[] = [];
  for (const key of keys) {
    const mesh = meshFor(models, key);
    if (!mesh) continue;
    selected.push(mesh);
    points.push(...hullCorners(mesh));
  }
  if (points.length === 0) return null;
  const local = coordinates === "object" && selected.length === 1;
  let axes: [THREE.Vector3, THREE.Vector3, THREE.Vector3];
  if (local) {
    const mesh = selected[0]!;
    mesh.updateWorldMatrix(true, false);
    const columns = [0, 1, 2].map((axis) =>
      new THREE.Vector3().setFromMatrixColumn(mesh.matrixWorld, axis).normalize(),
    );
    axes = columns as [THREE.Vector3, THREE.Vector3, THREE.Vector3];
  } else if (coordinates === "object") {
    axes = instanceAxes(models, keys[0]);
  } else {
    axes = [new THREE.Vector3(1, 0, 0), new THREE.Vector3(0, 1, 0), new THREE.Vector3(0, 0, 1)];
  }
  const min = new THREE.Vector3(Infinity, Infinity, Infinity);
  const max = new THREE.Vector3(-Infinity, -Infinity, -Infinity);
  for (const point of points) {
    const values = axes.map((axis) => point.dot(axis));
    for (let index = 0; index < 3; index += 1) {
      min.setComponent(index, Math.min(min.getComponent(index), values[index]));
      max.setComponent(index, Math.max(max.getComponent(index), values[index]));
    }
  }
  const half = max.clone().sub(min).multiplyScalar(0.5);
  let center = min.clone().add(max).multiplyScalar(0.5);
  let worldCenter = new THREE.Vector3()
    .addScaledVector(axes[0], center.x)
    .addScaledVector(axes[1], center.y)
    .addScaledVector(axes[2], center.z);
  if (local) {
    // One selected volume in Local: centre on the volume origin and extend the half size
    // to the farther extreme (`Selection.cpp:1190-1202`).
    const mesh = selected[0]!;
    const worldZero = new THREE.Vector3(0, 0, 0).applyMatrix4(mesh.matrixWorld);
    center = new THREE.Vector3(worldZero.dot(axes[0]), worldZero.dot(axes[1]), worldZero.dot(axes[2]));
    for (let axis = 0; axis < 3; axis += 1) {
      half.setComponent(
        axis,
        Math.max(
          Math.abs(center.getComponent(axis) - min.getComponent(axis)),
          Math.abs(center.getComponent(axis) - max.getComponent(axis)),
        ),
      );
    }
    center.set(0, 0, 0);
    worldCenter = worldZero;
  }
  const matrix = new THREE.Matrix4().makeBasis(axes[0], axes[1], axes[2]).setPosition(worldCenter);
  return { box: { min: half.clone().multiplyScalar(-1), max: half }, matrix };
}

function boxPositions(box: Box, matrix: THREE.Matrix4, autoDrop: boolean): number[] {
  const { min, max } = box;
  const size = max.clone().sub(min).multiplyScalar(0.2);
  const segments: [THREE.Vector3, THREE.Vector3][] = [];
  for (let index = 0; index < 8; index += 1) {
    const corner = new THREE.Vector3(index & 1 ? max.x : min.x, index & 2 ? max.y : min.y, index & 4 ? max.z : min.z);
    const directions = [
      new THREE.Vector3(index & 1 ? -1 : 1, 0, 0),
      new THREE.Vector3(0, index & 2 ? -1 : 1, 0),
      new THREE.Vector3(0, 0, index & 4 ? -1 : 1),
    ];
    for (let axis = 0; axis < 3; axis += 1) {
      const end = corner.clone().addScaledVector(directions[axis], size.getComponent(axis));
      segments.push([corner.clone(), end]);
    }
  }
  if (!autoDrop) {
    const head = 2;
    const gap = 1;
    const arrowHeight = 5;
    for (const [x, y] of [
      [min.x, min.y],
      [max.x, min.y],
      [max.x, max.y],
      [min.x, max.y],
    ]) {
      const tip = new THREE.Vector3(x, y, min.z - gap);
      const base = new THREE.Vector3(x, y, tip.z - arrowHeight);
      segments.push([base, tip]);
      segments.push([tip, new THREE.Vector3(tip.x + (x === min.x ? head : -head), tip.y, tip.z - head)]);
      segments.push([tip, new THREE.Vector3(tip.x, tip.y + (y === min.y ? head : -head), tip.z - head)]);
    }
  }
  return segments.flatMap(([start, end]) => {
    start.applyMatrix4(matrix);
    end.applyMatrix4(matrix);
    return [start.x, start.y, start.z, end.x, end.y, end.z];
  });
}

/**
 * `Selection::render` (`Selection.cpp:2006-2017, 2606-2760`): the white 20% corner brackets of
 * the selection box, auto-drop arrows when any selected object has auto_drop off, and yellow
 * boxes of the other copies of a part selected in Volume mode. Hidden while a gizmo runs
 * (`GLCanvas3D.cpp:10150-10158`).
 */
export class SelectionBox {
  readonly #white: LineSegments2;
  readonly #yellow: LineSegments2;
  probeCorners: number[] = [];
  readonly #whiteMaterial: LineMaterial;
  readonly #yellowMaterial: LineMaterial;

  constructor(scene: THREE.Scene) {
    const make = (color: number) => {
      const material = new LineMaterial({
        color,
        linewidth: 1.5,
        worldUnits: false,
        depthTest: true,
        depthWrite: false,
        depthFunc: THREE.LessEqualDepth,
        polygonOffset: true,
        polygonOffsetFactor: -1,
        polygonOffsetUnits: -1,
        transparent: true,
        resolution: new THREE.Vector2(1, 1),
      });
      const line = new LineSegments2(new LineSegmentsGeometry(), material);
      line.frustumCulled = false;
      line.renderOrder = 2;
      line.visible = false;
      scene.add(line);
      return { line, material };
    };
    const white = make(0xffffff);
    const yellow = make(0xffff00);
    this.#white = white.line;
    this.#whiteMaterial = white.material;
    this.#yellow = yellow.line;
    this.#yellowMaterial = yellow.material;
  }

  setResolution(width: number, height: number) {
    this.#whiteMaterial.resolution.set(width, height);
    this.#yellowMaterial.resolution.set(width, height);
  }

  update(options: {
    models: THREE.Group;
    scene: Scene | null;
    keys: readonly SelectionKey[] | null;
    coordinates: CoordinateType;
    mode: SelectionMode;
    visible: boolean;
  }) {
    const { models, scene, keys, coordinates, mode, visible } = options;
    if (!visible || !scene || !keys || keys.length === 0) {
      this.#white.visible = false;
      this.#yellow.visible = false;
      this.probeCorners = [];
      return;
    }
    models.updateMatrixWorld(true);
    const selected = orientedBox(models, keys, coordinates);
    const autoDrop = keys.every((key) => scene.objects[key[0]]?.instances[key[2]]?.auto_drop !== false);
    const white: number[] = selected ? boxPositions(selected.box, selected.matrix, autoDrop) : [];
    this.probeCorners = selected
      ? corners(selected.box).flatMap((corner) => {
          corner.applyMatrix4(selected.matrix);
          return [corner.x, corner.y, corner.z];
        })
      : [];
    this.#white.geometry.dispose();
    this.#white.geometry = new LineSegmentsGeometry().setPositions(white);
    this.#white.visible = white.length > 0;
    const yellow: number[] = [];
    if (mode === "volume") {
      const chosen = new Set(keys.map(([object, volume, instance]) => `${object}:${volume}:${instance}`));
      for (const [object, volume] of keys) {
        const instances = scene.objects[object]?.instances.length ?? 0;
        for (let instance = 0; instance < instances; instance += 1) {
          if (chosen.has(`${object}:${volume}:${instance}`)) continue;
          const other = orientedBox(models, [[object, volume, instance]], coordinates);
          if (other) yellow.push(...boxPositions(other.box, other.matrix, autoDrop));
        }
      }
    }
    this.#yellow.geometry.dispose();
    this.#yellow.geometry = new LineSegmentsGeometry().setPositions(yellow);
    this.#yellow.visible = yellow.length > 0;
  }

  dispose() {
    this.#white.geometry.dispose();
    this.#yellow.geometry.dispose();
    this.#whiteMaterial.dispose();
    this.#yellowMaterial.dispose();
  }
}
