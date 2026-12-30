import type { InstanceKey } from "@ares-slicer/wasm";
import { useEffect, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { cloneObjects } from "../state/clipboard";
import { currentPreferences } from "../state/preferenceActions";

/** The Clone dialog's count bounds (`CloneDialog.cpp:45`): the spin's 1 to 1000 copies. */
const MAX_COPIES = 1000;

/**
 * "Clone" (`Plater::clone_selection`, `Plater.cpp:22529-22535` →
 * `CloneDialog.cpp`): how many pasted copies of the selected objects,
 * and whether the current plate arranges afterwards. The arrange
 * checkbox reads `auto_arrange` (`CloneDialog.cpp:56-58`), seeded true
 * when unset (`AppConfig.cpp:512-513`).
 */
export function CloneDialog({ objects, onClose }: { objects: readonly InstanceKey[]; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [value, setValue] = useState("1");
  const [arrange, setArrange] = useState(() => currentPreferences().autoArrange);
  useEffect(() => dialog.current!.showModal(), []);
  const num = Number(value);
  const valid = value.trim() !== "" && Number.isInteger(num) && num >= 1 && num <= MAX_COPIES;
  return (
    <dialog ref={dialog} className="dialog" aria-labelledby="clone-title" onClose={onClose}>
      <DialogHeader id="clone-title" title="Clone" close={() => dialog.current!.close()} />
      <div className="dialog-body">
        <label className="field">
          <span>Number of copies:</span>
          <input
            type="number"
            min={1}
            max={MAX_COPIES}
            step={1}
            value={value}
            onChange={(event) => setValue(event.target.value)}
          />
        </label>
        <label className="field">
          <input type="checkbox" checked={arrange} onChange={(event) => setArrange(event.target.checked)} />
          <span>Auto arrange plate after cloning:</span>
        </label>
      </div>
      <footer className="dialog-footer">
        <button className="button" onClick={() => dialog.current!.close()}>
          Cancel
        </button>
        <button
          className="button primary"
          disabled={!valid}
          onClick={() => {
            void cloneObjects(objects, num, arrange);
            dialog.current!.close();
          }}
        >
          OK
        </button>
      </footer>
    </dialog>
  );
}
