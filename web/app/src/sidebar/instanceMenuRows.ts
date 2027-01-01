import type { MenuRow } from "../shell/MenuRows";
import type { Scene } from "@ares-slicer/wasm";
import type { FilamentSelection } from "../state/filamentAssignment";
import { separateInstances } from "../state/menuCommands";
import { instanceEdits } from "./instanceEdits";

export function instanceMenuRows(
  scene: Scene,
  objectId: number,
  selection: readonly FilamentSelection[],
  disabled: boolean,
): MenuRow[] {
  const index = scene.objects.findIndex(({ id }) => id === objectId);
  const item = scene.objects[index];
  if (index < 0 || !item) return [];
  const instances = [...new Set(selection.flatMap((t) => (typeof t.instance === "number" ? [t.instance] : [])))];
  const all = instances.length === item.instances.length && item.instances.length > 0;
  const label = all ? "Set as Individual Objects" : "Set as An Individual Object";
  return [
    {
      label,
      title: label,
      disabled: disabled || !instanceEdits(item).separate || instances.length === 0,
      run: () => void separateInstances(index, instances),
    },
  ];
}
