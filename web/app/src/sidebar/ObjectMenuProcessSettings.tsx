import { useEffect, useState } from "react";
import { copyProcessSettings, pasteProcessSettings } from "../state/processSettings";
import { useApp } from "../state/store";

/** `MenuFactory::append_menu_item_per_object_process` (`GUI_Factories.cpp:2529-2544`). */
export function ObjectMenuProcessSettings({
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
  const plater = useApp((state) => state.plater);
  const scene = useApp((state) => state.scene);
  const object = scene?.objects.findIndex(({ id }) => id === objectId) ?? -1;
  const volumeIndex =
    volume === undefined || object < 0
      ? undefined
      : scene?.objects[object].volumes.findIndex(({ id }) => id === volume);
  const [canPaste, setCanPaste] = useState(false);
  useEffect(() => {
    if (!plater || object < 0) return;
    let stale = false;
    void plater.canPasteProcessSettings(object, volumeIndex ?? null).then((value) => !stale && setCanPaste(value));
    return () => {
      stale = true;
    };
  }, [plater, object, volumeIndex]);
  if (object < 0 || (volume !== undefined && (volumeIndex === undefined || volumeIndex < 0))) return null;
  return (
    <>
      <button
        type="button"
        role="menuitem"
        title="Copy Process Settings"
        disabled={disabled}
        onClick={() => {
          onClose();
          void copyProcessSettings(object, volumeIndex);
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
          void pasteProcessSettings(object, volumeIndex);
        }}
      >
        Paste Process Settings
      </button>
    </>
  );
}
