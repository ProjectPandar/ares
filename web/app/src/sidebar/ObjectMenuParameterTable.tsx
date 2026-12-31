import { openObjectTable } from "../state/objectTable";

/** `MenuFactory::append_menu_item_per_object_settings` (`GUI_Factories.cpp:2549-2566`). */
export function ObjectMenuParameterTable({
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
  return (
    <button
      type="button"
      role="menuitem"
      title="Edit in Parameter Table"
      disabled={disabled}
      onClick={() => {
        onClose();
        openObjectTable(objectId, volume);
      }}
    >
      Edit in Parameter Table
    </button>
  );
}
