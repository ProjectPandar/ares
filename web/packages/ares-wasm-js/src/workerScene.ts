import type { SceneData } from "./wasm/ares_wasm.js";
import type { Scene } from "./types.js";

/** G-code and libvgcode toolpaths of a processed slice; its vertices stay loaded for `viewRange`. */
export function sceneResult(data: SceneData): [Scene, Transferable[]] {
  try {
    const positions = data.takePositions();
    const indices = data.takeIndices();
    const scene: Scene = { ...JSON.parse(data.metadata), positions, indices };
    return [scene, [positions.buffer, indices.buffer]];
  } finally {
    data.free();
  }
}
