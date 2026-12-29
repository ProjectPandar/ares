import { fixModel } from "../state/fixModel";
import { sameTarget } from "../state/filamentAssignment";
import { useApp } from "../state/store";

/**
 * MenuFactory::append_menu_item_fix_through_cgal (`GUI_Factories.cpp:1066-1073`):
 * object/part Fix Model, multi-object direct item and multi-volume Modify submenu.
 * Enabled by `Plater::can_fix_through_cgal` whenever the selection names an object or volume.
 */
export function FixModelMenuItem({
  objectId,
  volume,
  multiObjects,
  disabled,
  onClose,
}: {
  objectId: number;
  volume?: number;
  multiObjects: readonly number[];
  disabled: boolean;
  onClose: () => void;
}) {
  const scene = useApp((state) => state.scene);
  const selected = useApp((state) => state.filamentSelection);
  if (!scene) return null;
  const object = scene.objects.findIndex(({ id }) => id === objectId);
  if (object < 0) return null;
  const target = { object: objectId, volume };
  const targets = selected.some((item) => sameTarget(item, target)) ? selected : [target];
  const selectedVolumes =
    targets.every((item) => item.volume !== undefined) && targets.every((item) => item.object === objectId)
      ? targets.map((item) => scene.objects[object].volumes.findIndex(({ id }) => id === item.volume))
      : [];
  let run: (() => Promise<void>) | null = null;
  if (multiObjects.length > 1) {
    run = () => fixModel({ kind: "objects", objects: multiObjects });
  } else if (selectedVolumes.length > 0 && selectedVolumes.every((index) => index >= 0)) {
    // Native fixes selected parts of the object (`get_selection_indexes` vol_idxs path).
    run = () => fixModel({ kind: "volumes", object, volumes: selectedVolumes });
  } else if (volume !== undefined) {
    const volumeIndex = scene.objects[object].volumes.findIndex(({ id }) => id === volume);
    if (volumeIndex >= 0) run = () => fixModel({ kind: "volumes", object, volumes: [volumeIndex] });
  } else {
    run = () => fixModel({ kind: "objects", objects: [object] });
  }
  if (!run) return null;
  return (
    <button
      type="button"
      role="menuitem"
      disabled={disabled}
      onClick={() => {
        onClose();
        if (run) void run();
      }}
    >
      Fix Model
    </button>
  );
}
