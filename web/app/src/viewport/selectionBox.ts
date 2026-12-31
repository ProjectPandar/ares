import * as THREE from "three";

export type Box = { min: THREE.Vector3; max: THREE.Vector3 };

/** `Selection::render_bounding_box` (`Selection.cpp:2645-2715`): the 20% corner brackets of a box. */
export function boxPositions(box: Box, matrix: THREE.Matrix4, autoDrop: boolean): number[] {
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
