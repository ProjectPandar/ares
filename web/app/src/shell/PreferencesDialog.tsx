import { useEffect, useRef } from "react";
import { clearSavePresetChoice, clearSaveProjectChoice } from "../state/persistence";
import { DialogHeader } from "./DialogHeader";

/** The browser Preferences dialog, limited to the remembered-choice buttons (Preferences.cpp:1975-1990). */
export function PreferencesDialog({ onClose }: { onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current!.showModal(), []);
  return (
    <dialog ref={dialog} className="dialog" aria-labelledby="preferences-title" onClose={onClose}>
      <DialogHeader id="preferences-title" title="Preferences" close={() => dialog.current!.close()} />
      <div className="dialog-body">
        <h2>Clear my choice on...</h2>
        <div className="preferences-row">
          <span>Unsaved projects</span>
          <button
            type="button"
            className="button"
            aria-label="Clear my choice on the unsaved projects."
            onClick={() => clearSaveProjectChoice()}
          >
            Clear
          </button>
        </div>
        <div className="preferences-row">
          <span>Unsaved presets</span>
          <button
            type="button"
            className="button"
            aria-label="Clear my choice on the unsaved presets."
            onClick={() => clearSavePresetChoice()}
          >
            Clear
          </button>
        </div>
      </div>
    </dialog>
  );
}
