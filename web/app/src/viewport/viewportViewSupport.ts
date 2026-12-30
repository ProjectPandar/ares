import type { Scene } from "@ares-slicer/wasm";
import type { ViewPreset } from "./camera";
import type { GizmoMode } from "./gizmos";

/** GLCanvas3D::on_char with Ctrl/Cmd: 0 plate + zoom_to_bed, 1-6 axis views. */
export const VIEW_KEYS: Record<string, ViewPreset> = {
  "0": "plate",
  "1": "top",
  "2": "bottom",
  "3": "front",
  "4": "rear",
  "5": "left",
  "6": "right",
};

/** Plate thumbnail pixels: the plate toolbar's 96 CSS px at 2x. */
export const THUMBNAIL_SIZE = 192;

/** `scene` with the instances of plate `index` only. */
export function currentPlateScene(scene: Scene, index: number): Scene {
  const on = new Set(scene.plates[index]?.instances.map(([object, instance]) => `${object}:${instance}`));
  return {
    ...scene,
    objects: scene.objects.map((object) => ({
      ...object,
      instances: object.instances.filter(({ id: [objectId, instanceId] }) => on.has(`${objectId}:${instanceId}`)),
    })),
  };
}

/** GLGizmosManager's gizmo keys (GLGizmoMove3D, Rotate3D, Scale3D::on_init). */
export const GIZMO_KEYS: Record<string, GizmoMode> = {
  m: "move",
  r: "rotate",
  s: "scale",
  f: "flatten",
  c: "cut",
  e: "brimEars",
  l: "supportPainting",
  p: "seamPainting",
  h: "fuzzyPainting",
  u: "measure",
  y: "assemble",
};
