import { openSimplify } from "../state/simplify";
import { useApp } from "../state/store";

/** `MenuFactory::append_menu_item_simplify`: enabled by `Plater::can_simplify`. */
export function SimplifyMenuItem({
  objectId,
  volume,
  disabled,
  onClose,
}: {
  objectId: number;
  volume?: number;
  disabled: boolean;
  onClose: () => void;
}) {
  const open = useApp((state) => state.simplify !== null);
  const present = useApp((state) => state.scene?.objects.some(({ id }) => id === objectId) ?? false);
  return (
    <button
      type="button"
      role="menuitem"
      title="Simplify the selected object"
      disabled={disabled || !present || open}
      onClick={() => {
        onClose();
        openSimplify(objectId, volume);
      }}
    >
      Simplify Model
    </button>
  );
}
