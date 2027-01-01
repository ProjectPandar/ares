import type { ProjectSettings } from "@ares-slicer/wasm";

export interface BedShape {
  polygon: [number, number][];
  height: number;
}

const DEFAULT_BED: BedShape = {
  polygon: [
    [0, 0],
    [256, 0],
    [256, 256],
    [0, 256],
  ],
  height: 256,
};

function parsePoint(value: unknown): [number, number] | null {
  const [x, y] = Array.isArray(value) ? value.map(Number) : String(value).split("x").map(Number);
  return Number.isFinite(x) && Number.isFinite(y) ? [x, y] : null;
}

/** `bed_exclude_area` → rounded rectangle (1 mm, 8 points per corner) or raw polygon (`PartPlate.cpp:5114-5178`). */
export function bedExcludeAreas(settings: ProjectSettings | null): [number, number][][] {
  const raw = settings?.printer.bed_exclude_area;
  const list = Array.isArray(raw) ? raw : typeof raw === "string" ? raw.split(",") : [];
  const points = list.map(parsePoint).filter((point): point is [number, number] => point !== null);
  if (points.length < 3) return [];
  if (points.length !== 4) return [points];
  const rounded: [number, number][] = [];
  const radius = 1;
  const corners = [
    { center: [points[0][0] + radius, points[0][1] + radius], start: Math.PI, stop: 1.5 * Math.PI },
    { center: [points[1][0] - radius, points[1][1] + radius], start: 1.5 * Math.PI, stop: 2 * Math.PI },
    { center: [points[2][0] - radius, points[2][1] - radius], start: 0, stop: 0.5 * Math.PI },
    { center: [points[3][0] + radius, points[3][1] - radius], start: 0.5 * Math.PI, stop: Math.PI },
  ];
  for (const { center, start, stop } of corners) {
    const steps = (stop - start) / 7;
    for (let j = 0; j < 8; j++) {
      const angle = start + j * steps;
      rounded.push([center[0] + Math.cos(angle) * radius, center[1] + Math.sin(angle) * radius]);
    }
  }
  return [rounded];
}

/** `printable_area` / `printable_height` → bed outline (Bed3D::set_shape input). */
export function bedFromSettings(settings: ProjectSettings | null): BedShape {
  const area = settings?.printer.printable_area;
  const raw = Array.isArray(area) ? area : typeof area === "string" ? area.split(",") : [];
  const polygon = raw.map(parsePoint).filter((point) => point !== null);
  const height = Number(settings?.printer.printable_height);
  return polygon.length >= 3
    ? { polygon, height: Number.isFinite(height) && height > 0 ? height : DEFAULT_BED.height }
    : DEFAULT_BED;
}
