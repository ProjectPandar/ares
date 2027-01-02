import type { Scene } from "@ares-slicer/wasm";

export interface FrameBox {
  min: [number, number, number];
  max: [number, number, number];
}

function transform(matrix: readonly number[], [x, y, z]: [number, number, number]): [number, number, number] {
  return [
    matrix[0]! * x + matrix[4]! * y + matrix[8]! * z + matrix[12]!,
    matrix[1]! * x + matrix[5]! * y + matrix[9]! * z + matrix[13]!,
    matrix[2]! * x + matrix[6]! * y + matrix[10]! * z + matrix[14]!,
  ];
}

/** The world bounding box of one volume of one instance (`GLGizmoMeshBoolean.cpp:160-186`). */
export function volumeFrame(scene: Scene, objectId: number, volumeId: number, instanceIndex: number): FrameBox | null {
  const object = scene.objects.find(({ id }) => id === objectId);
  const volume = object?.volumes.find(({ id }) => id === volumeId);
  const instance = object?.instances[instanceIndex] ?? object?.instances[0];
  if (!object || !volume || !instance) return null;
  const min: [number, number, number] = [Infinity, Infinity, Infinity];
  const max: [number, number, number] = [-Infinity, -Infinity, -Infinity];
  for (let index = 0; index < volume.vertexCount; index += 1) {
    const offset = (volume.vertexOffset + index) * 3;
    const local = transform(volume.matrix, [
      scene.positions[offset]!,
      scene.positions[offset + 1]!,
      scene.positions[offset + 2]!,
    ]);
    const world = transform(instance.matrix, local);
    for (let axis = 0; axis < 3; axis += 1) {
      min[axis] = Math.min(min[axis]!, world[axis]!);
      max[axis] = Math.max(max[axis]!, world[axis]!);
    }
  }
  return Number.isFinite(min[0]) ? { min, max } : null;
}
