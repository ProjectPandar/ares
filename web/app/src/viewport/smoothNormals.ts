import type { Scene } from "@ares-slicer/wasm";
import { slicer } from "../state/slicer";
import type { SceneSmoothNormals } from "./models";

interface Cached {
  indices: Uint32Array;
  promise: Promise<SceneSmoothNormals>;
}

const cache = new WeakMap<Float32Array, Cached>();

/** Core `its_smooth_corner_normals` per volume, computed once per scene mesh arrays (`TriangleMesh.cpp:1634`). */
export function sceneSmoothNormals(scene: Scene): Promise<SceneSmoothNormals> {
  const cached = cache.get(scene.positions);
  if (cached?.indices === scene.indices) return cached.promise;
  const promise = Promise.all(
    scene.objects.map(async (object) => ({
      volumes: await Promise.all(
        object.volumes.map(async (volume) => {
          if (volume.indexCount === 0) return undefined;
          const start = volume.vertexOffset * 3;
          const positions = scene.positions.slice(start, start + volume.vertexCount * 3);
          const indices = scene.indices.slice(volume.indexOffset, volume.indexOffset + volume.indexCount);
          return slicer.smoothCornerNormals(positions, indices, 5);
        }),
      ),
    })),
  ).then((objects) => objects.map(({ volumes }) => volumes));
  cache.set(scene.positions, { indices: scene.indices, promise });
  return promise;
}
