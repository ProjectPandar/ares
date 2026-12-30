import type { PlaterSession, Scene, TextVolumeType } from "@ares-slicer/wasm";
import type { EmbossTarget } from "../state/embossText";

export type Operation = TextVolumeType;
export const OPERATIONS: [Operation, string][] = [
  ["ModelPart", "Join"],
  ["NegativeVolume", "Cut"],
  ["ParameterModifier", "Modifier"],
];

export function findInitialTarget(
  plater: PlaterSession | null,
  scene: Scene | null,
  selectedObject: number | null,
  selection: { object: number; volume?: number }[],
): EmbossTarget | null {
  if (!plater || !scene) return null;
  let object = -1;
  let volume = -1;
  if (selection.length === 1) {
    object = scene.objects.findIndex(({ id }) => id === selection[0].object);
    if (object >= 0 && selection[0].volume !== undefined)
      volume = scene.objects[object].volumes.findIndex(({ id }) => id === selection[0].volume);
  }
  if (object < 0 && selectedObject !== null) object = scene.objects.findIndex(({ id }) => id === selectedObject);
  if (object < 0) return null;
  const item = scene.objects[object];
  if (volume < 0 && item.volumes.length === 1) volume = 0;
  if (volume < 0) return null;
  return { object, volume, objectId: item.id, volumeId: item.volumes[volume].id };
}

export function messageOf(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}
