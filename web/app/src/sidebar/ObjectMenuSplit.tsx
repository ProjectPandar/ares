import type { FilamentSelection } from "../state/filamentAssignment";
import { splitToObjects, splitToParts } from "../state/platerOps";
import { splitAvailability } from "../state/split";
import { useApp } from "../state/store";

/** The context menu's "Split:" items (`GUI_Factories.cpp:1377-1395`). */
export function ObjectMenuSplit({
  target,
  disabled,
  onClose,
}: {
  target: FilamentSelection;
  disabled: boolean;
  onClose: () => void;
}) {
  const scene = useApp((state) => state.scene);
  const split = splitAvailability(scene, [target]);
  if (!split) return null;
  return (
    <>
      <div className="context-menu-label" role="presentation">
        Split:
      </div>
      <button
        type="button"
        role="menuitem"
        title="Split the selected object into multiple objects"
        disabled={disabled || !split.toObjects}
        onClick={() => {
          onClose();
          void splitToObjects(split.object);
        }}
      >
        To Objects
      </button>
      <button
        type="button"
        role="menuitem"
        title="Split the selected object into multiple parts"
        disabled={disabled || !split.toParts}
        onClick={() => {
          onClose();
          void splitToParts(split.object, split.volumeIndex);
        }}
      >
        To Parts
      </button>
    </>
  );
}
