import type { ProcessSettingsClipboard, Scene, SceneObject } from "@ares-slicer/wasm";
import type { FilamentSelection } from "../../state/filamentAssignment";
import type { DropMenu, FlushMenu } from "../objectMenuState";

export type MenuContext = {
  scene: Scene;
  selection: readonly FilamentSelection[];
  clipboard: ProcessSettingsClipboard | null;
  objectId: number;
  volume?: number;
  instance?: number;
  busy: boolean;
  objectIndex: number;
  onClose: () => void;
  onClone?: (object: number, instance?: number) => void;
  onCopies?: () => void;
  openReplace?: (object: number, volume: number) => void;
  flush: FlushMenu | null;
  drop: DropMenu;
  editText?: boolean;
  editSvg?: boolean;
};

export const selectedObject = (scene: Scene, objectId: number) => scene.objects.find(({ id }) => id === objectId);
export const objectIndex = (scene: Scene, objectId: number) => scene.objects.findIndex(({ id }) => id === objectId);
export const targetVolume = (object: SceneObject | undefined, volumeId?: number) =>
  volumeId === undefined ? undefined : object?.volumes.find(({ id }) => id === volumeId);

export function targetsOf(ctx: MenuContext) {
  return ctx.selection.length
    ? [...ctx.selection]
    : [{ object: ctx.objectId, volume: ctx.volume, instance: ctx.instance }];
}
