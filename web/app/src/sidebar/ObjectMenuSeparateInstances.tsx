import type { FilamentTarget } from "@ares-slicer/wasm";
import { useApp } from "../state/store";
import { separateInstances } from "../state/menuCommands";
import { instanceEdits } from "./instanceEdits";

/**
 * "Set as An Individual Object" / "Set as Individual Objects"
 * (`GUI_Factories.cpp:983-1003`, `GUI_ObjectList.cpp:6395-6416`), enabled by
 * `can_set_instance_to_object` (`Plater.cpp:14898-14903`).
 */
export function ObjectMenuSeparateInstances({
  object,
  objectId,
  targets,
  disabled,
  onClose,
}: {
  object: number;
  objectId: number;
  targets: readonly (FilamentTarget & { instance?: number })[];
  disabled: boolean;
  onClose: () => void;
}) {
  const sceneObject = useApp((state) => state.scene?.objects[object]);
  const count = sceneObject?.instances.length ?? 0;
  const own = targets.filter((target) => target.object === objectId && target.volume === undefined);
  const whole = own.some((target) => target.instance === undefined);
  const instances = whole
    ? Array.from({ length: count }, (_, index) => index)
    : [...new Set(own.flatMap((target) => (typeof target.instance === "number" ? [target.instance] : [])))];
  const label = instances.length === count && count > 0 ? "Set as Individual Objects" : "Set as An Individual Object";
  return (
    <button
      type="button"
      role="menuitem"
      title={label}
      disabled={disabled || !instanceEdits(sceneObject).separate || instances.length === 0}
      onClick={() => {
        onClose();
        void separateInstances(object, instances);
      }}
    >
      {label}
    </button>
  );
}
