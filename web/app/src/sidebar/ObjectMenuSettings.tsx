import type { FilamentSelection } from "../state/filamentAssignment";
import { canCopySettings, canPasteSettings, copySettings, pasteSettings } from "../state/settingsClipboard";
import { useApp } from "../state/store";

/** The settings items of `MenuFactory::append_menu_item_per_object_process` (GUI_Factories.cpp:2510-2532). */
export function ObjectMenuSettings({
  targets,
  disabled,
  onClose,
}: {
  targets: readonly FilamentSelection[];
  disabled: boolean;
  onClose: () => void;
}) {
  const copied = useApp((state) => state.settingsCopied);
  return (
    <>
      <button
        type="button"
        role="menuitem"
        disabled={disabled || !canCopySettings(targets)}
        onClick={() => {
          onClose();
          void copySettings(targets[0]);
        }}
      >
        Copy Process Settings
      </button>
      <button
        type="button"
        role="menuitem"
        disabled={disabled || !canPasteSettings(targets, copied)}
        onClick={() => {
          onClose();
          void pasteSettings(targets);
        }}
      >
        Paste Process Settings
      </button>
    </>
  );
}
