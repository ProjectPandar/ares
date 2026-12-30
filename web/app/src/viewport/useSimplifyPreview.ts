import type { Scene } from "@ares-slicer/wasm";
import { useEffect, useMemo } from "react";
import { useApp } from "../state/store";
import type { Viewport } from "./Viewport";

function previewScene(
  scene: Scene,
  objectId: number,
  volumeId: number,
  preview: { vertices: Float32Array; indices: Uint32Array },
): Scene {
  const vertices = scene.positions;
  const indices = scene.indices;
  let vertexCount = 0;
  let indexCount = 0;
  for (const object of scene.objects) {
    for (const volume of object.volumes) {
      const replacement = object.id === objectId && volume.id === volumeId;
      vertexCount += replacement ? preview.vertices.length / 3 : volume.vertexCount;
      indexCount += replacement ? preview.indices.length : volume.indexCount;
    }
  }
  const positions = new Float32Array(vertexCount * 3);
  const nextIndices = new Uint32Array(indexCount);
  let vertexOffset = 0;
  let indexOffset = 0;
  const objects = scene.objects.map((object) => ({
    ...object,
    volumes: object.volumes.map((volume) => {
      const replacement = object.id === objectId && volume.id === volumeId;
      const count = replacement ? preview.vertices.length / 3 : volume.vertexCount;
      const triangles = replacement ? preview.indices.length : volume.indexCount;
      if (replacement) {
        positions.set(preview.vertices, vertexOffset * 3);
        nextIndices.set(preview.indices, indexOffset);
      } else {
        positions.set(
          vertices.subarray(volume.vertexOffset * 3, (volume.vertexOffset + volume.vertexCount) * 3),
          vertexOffset * 3,
        );
        nextIndices.set(indices.subarray(volume.indexOffset, volume.indexOffset + volume.indexCount), indexOffset);
      }
      const next = {
        ...volume,
        vertexOffset,
        vertexCount: count,
        indexOffset,
        indexCount: triangles,
        paintTimestamps: replacement ? { color: 0, support: 0, seam: 0, fuzzy: 0 } : volume.paintTimestamps,
      };
      vertexOffset += count;
      indexOffset += triangles;
      return next;
    }),
  }));
  return { ...scene, positions, indices: nextIndices, objects };
}

function wireframeLines(
  scene: Scene,
  objectId: number,
  volumeId: number,
  preview: { vertices: Float32Array; indices: Uint32Array },
): Float32Array {
  const object = scene.objects.find(({ id }) => id === objectId);
  const volume = object?.volumes.find(({ id }) => id === volumeId);
  if (!object || !volume) return new Float32Array();
  const edges = new Set<string>();
  const lines: number[] = [];
  const local = (index: number) => [
    preview.vertices[index * 3],
    preview.vertices[index * 3 + 1],
    preview.vertices[index * 3 + 2],
  ];
  const multiply = (m: readonly number[], [x, y, z]: number[]) => [
    m[0] * x + m[4] * y + m[8] * z + m[12],
    m[1] * x + m[5] * y + m[9] * z + m[13],
    m[2] * x + m[6] * y + m[10] * z + m[14],
  ];
  for (let t = 0; t < preview.indices.length; t += 3) {
    const triangle = [preview.indices[t], preview.indices[t + 1], preview.indices[t + 2]];
    for (const [a, b] of [
      [triangle[0], triangle[1]],
      [triangle[1], triangle[2]],
      [triangle[2], triangle[0]],
    ]) {
      const key = a < b ? `${a}:${b}` : `${b}:${a}`;
      if (edges.has(key)) continue;
      edges.add(key);
      for (const point of [a, b]) {
        const localPoint = multiply(volume.matrix, local(point));
        for (const instance of object.instances) {
          const world = multiply(instance.matrix, localPoint);
          lines.push(world[0], world[1], world[2]);
        }
      }
    }
  }
  return new Float32Array(lines);
}

/** Replaces the worked volume with the preview mesh while Simplify is open and draws its wireframe. */
export function useSimplifyPreview(viewport: Viewport | null, scene: Scene | null, editable: boolean): Scene | null {
  const tool = useApp((state) => state.simplify);
  const objectId = tool?.objectId;
  const volumeId = tool?.volumeId;
  const preview = tool?.preview ?? null;
  const showWireframe = tool?.showWireframe ?? false;
  const base = useMemo(() => {
    if (!editable || !scene || !preview || objectId === undefined || volumeId === undefined) return scene;
    return previewScene(scene, objectId, volumeId, preview);
  }, [editable, scene, preview, objectId, volumeId]);
  useEffect(() => {
    if (!viewport) return;
    if (!editable || !scene || !preview || !showWireframe || objectId === undefined || volumeId === undefined) {
      viewport.setWireframe(null);
      return;
    }
    viewport.setWireframe(wireframeLines(scene, objectId, volumeId, preview));
    return () => viewport.setWireframe(null);
  }, [viewport, editable, scene, preview, showWireframe, objectId, volumeId]);
  return base;
}
