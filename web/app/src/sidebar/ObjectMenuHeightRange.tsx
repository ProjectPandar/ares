import { addHeightRangeModifier } from "../state/layerRanges";

/** MenuFactory::append_menu_item_layers_editing (GUI_Factories.cpp:826-831). */
export function ObjectMenuHeightRange({
  objectId,
  disabled,
  onClose,
}: {
  objectId: number;
  disabled: boolean;
  onClose: () => void;
}) {
  return (
    <button
      type="button"
      role="menuitem"
      title="Height Range Modifier"
      disabled={disabled}
      onClick={() => {
        onClose();
        void addHeightRangeModifier(objectId);
      }}
    >
      Height Range Modifier
    </button>
  );
}
