import type { GeometryInput } from "./loadGeometry";
import type { Scene } from "@ares-slicer/wasm";

export function sceneFormat(inputs: readonly GeometryInput[]): Scene["format"] {
  const names = inputs.map(({ file }) => file.name);
  if (names.every((name) => /\.(step|stp)$/i.test(name))) return "step";
  if (names.some((name) => /\.3mf$/i.test(name))) return "3mf";
  const first = names[0]?.toLowerCase() ?? "";
  if (first.endsWith(".obj")) return "obj";
  if (first.endsWith(".glb")) return "glb";
  if (first.endsWith(".amf")) return "amf";
  if (first.endsWith(".drc")) return "drc";
  return "stl";
}

export async function readBatchFiles(inputs: readonly GeometryInput[]) {
  return Promise.all(
    inputs.map(async ({ file }) => ({
      name: file.name,
      bytes: file instanceof File ? new Uint8Array(await file.arrayBuffer()) : file.bytes,
    })),
  );
}
