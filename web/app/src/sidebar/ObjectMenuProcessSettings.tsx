import type { FilamentSelection } from "../state/filamentAssignment";
import {
  copyProcessSettings,
  pasteProcessSettings,
  processSettingsKind,
  type ProcessSettingsTarget,
} from "../state/processSettings";
import { useApp } from "../state/store";

/** `MenuFactory::append_menu_item_per_object_process` (`GUI_Factories.cpp:2529-2544`). */
export function ObjectMenuProcessSettings({
  selection,
  disabled,
  onClose,
}: {
  selection: readonly FilamentSelection[];
  disabled: boolean;
  onClose: () => void;
}) {
  const scene = useApp((state) => state.scene);
  const clipboard = useApp((state) => state.processSettingsClipboard);
  const targets: ProcessSettingsTarget[] = [];
  for (const target of selection) {
    const object = scene?.objects.findIndex(({ id }) => id === target.object) ?? -1;
    if (object < 0) return null;
    if (target.volume === undefined) {
      targets.push({ object });
      continue;
    }
    const volume = scene!.objects[object].volumes.findIndex(({ id }) => id === target.volume);
    if (volume < 0) return null;
    targets.push({ object, volume });
  }
  if (targets.length === 0) return null;
  const canPaste = clipboard !== null && clipboard.kind === processSettingsKind(targets[0]);
  return (
    <>
      <button
        type="button"
        role="menuitem"
        title="Copy Process Settings"
        disabled={disabled || targets.length !== 1}
        onClick={() => {
          onClose();
          void copyProcessSettings(targets);
        }}
      >
        Copy Process Settings
      </button>
      <button
        type="button"
        role="menuitem"
        title="Paste Process Settings"
        disabled={disabled || !canPaste}
        onClick={() => {
          onClose();
          void pasteProcessSettings(targets);
        }}
      >
        Paste Process Settings
      </button>
    </>
  );
}
