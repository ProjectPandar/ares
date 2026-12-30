import type { Scene, SceneObject, ScenePlate, SceneVolume } from "@ares-slicer/wasm";

type Point = [number, number];
type Matrix = readonly number[];

function bedPolygon(scene: Scene, areaOverride?: unknown): Point[] {
  const area = areaOverride ?? scene.settings?.printer.printable_area;
  const raw = Array.isArray(area) ? area : typeof area === "string" ? area.split(",") : [];
  return raw
    .map((point): Point | null => {
      const [x, y] = Array.isArray(point) ? point.map(Number) : String(point).split("x").map(Number);
      return Number.isFinite(x) && Number.isFinite(y) ? [x, y] : null;
    })
    .filter((point): point is Point => point !== null);
}

function onSegment(point: Point, a: Point, b: Point): boolean {
  const cross = (point[0] - a[0]) * (b[1] - a[1]) - (point[1] - a[1]) * (b[0] - a[0]);
  if (Math.abs(cross) > 1e-9) return false;
  return (
    point[0] >= Math.min(a[0], b[0]) - 1e-9 &&
    point[0] <= Math.max(a[0], b[0]) + 1e-9 &&
    point[1] >= Math.min(a[1], b[1]) - 1e-9 &&
    point[1] <= Math.max(a[1], b[1]) + 1e-9
  );
}

function inside(point: Point, polygon: readonly Point[]): boolean {
  let result = false;
  for (let i = 0, j = polygon.length - 1; i < polygon.length; j = i++) {
    const a = polygon[i];
    const b = polygon[j];
    if (onSegment(point, a, b)) return true;
    const crosses =
      a[1] > point[1] !== b[1] > point[1] && point[0] < ((b[0] - a[0]) * (point[1] - a[1])) / (b[1] - a[1]) + a[0];
    if (crosses) result = !result;
  }
  return result;
}

function transform(matrix: Matrix, [x, y, z]: [number, number, number]): [number, number, number] {
  return [
    matrix[0] * x + matrix[4] * y + matrix[8] * z + matrix[12],
    matrix[1] * x + matrix[5] * y + matrix[9] * z + matrix[13],
    matrix[2] * x + matrix[6] * y + matrix[10] * z + matrix[14],
  ];
}

function volumeBounds(scene: Scene, volume: SceneVolume): [number, number, number, number, number, number] | null {
  if (!volume.vertexCount) return null;
  let minX = Infinity;
  let minY = Infinity;
  let minZ = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  let maxZ = -Infinity;
  for (let i = 0; i < volume.vertexCount; i++) {
    const at = (volume.vertexOffset + i) * 3;
    const x = scene.positions[at];
    const y = scene.positions[at + 1];
    const z = scene.positions[at + 2];
    minX = Math.min(minX, x);
    maxX = Math.max(maxX, x);
    minY = Math.min(minY, y);
    maxY = Math.max(maxY, y);
    minZ = Math.min(minZ, z);
    maxZ = Math.max(maxZ, z);
  }
  return [minX, minY, minZ, maxX, maxY, maxZ];
}

function entryInside(
  scene: Scene,
  polygon: readonly Point[],
  plate: ScenePlate,
  object: SceneObject,
  instanceIndex: number,
  bounds: Map<SceneVolume, [number, number, number, number, number, number] | null>,
): boolean {
  const instance = object.instances.find((item) => item.id[1] === instanceIndex);
  if (!instance) return true;
  const origin = plate.origin ?? [0, 0];
  for (const volume of object.volumes) {
    let box = bounds.get(volume);
    if (box === undefined) {
      box = volumeBounds(scene, volume);
      bounds.set(volume, box);
    }
    if (!box) continue;
    const [minX, minY, minZ, maxX, maxY, maxZ] = box;
    for (const x of [minX, maxX]) {
      for (const y of [minY, maxY]) {
        for (const z of [minZ, maxZ]) {
          const world = transform(instance.matrix, transform(volume.matrix, [x, y, z]));
          if (!inside([world[0] - origin[0], world[1] - origin[1]], polygon)) return false;
        }
      }
    }
  }
  return true;
}

/** Removes plate instances whose bounding box is outside the composed bed (`PartPlate::contains_instance_totally`). */
export function filterPlatesByBed(scene: Scene, areaOverride?: unknown): Scene {
  const polygon = bedPolygon(scene, areaOverride);
  if (polygon.length < 3 || !scene.plates.length) return scene;
  const objects = new Map(scene.objects.map((object) => [object.id, object]));
  const bounds = new Map<SceneVolume, [number, number, number, number, number, number] | null>();
  const plates = scene.plates.map((plate) => ({
    ...plate,
    instances: plate.instances.filter(([objectId, instanceIndex]) => {
      const object = objects.get(objectId);
      return !object || entryInside(scene, polygon, plate, object, instanceIndex, bounds);
    }),
  }));
  return { ...scene, plates };
}
