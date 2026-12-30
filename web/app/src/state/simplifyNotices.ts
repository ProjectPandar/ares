import type { Scene } from "@ares-slicer/wasm";

export interface SimplifySuggestion {
  id: number;
  name: string;
  volumeId: number;
}

/** Core decides which loaded objects are over the simplify limit (`SceneObject.simplifySuggestion`). */
export function simplifyNoticeObjects(scene: Scene | null): SimplifySuggestion[] {
  return (scene?.objects ?? [])
    .filter((object) => object.simplifySuggestion === true)
    .map((object) => ({ id: object.id, name: object.name, volumeId: object.volumes[0]?.id ?? 0 }));
}
