import { useEffect, useRef, useState } from "react";
import { answerProjectPresetWarning, presetWarningText, presetWarningTitle } from "../state/projectPresetWarning";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";

/** `MessageDialog` + `show_dsa_button` for `PresetBundle::validate_presets` (`Plater.cpp:9596-9622`). */
export function ProjectPresetWarningDialog() {
  const warning = useApp((state) => state.projectPresetWarning);
  const [dontShow, setDontShow] = useState(false);
  const dialog = useRef<HTMLDialogElement>(null);
  const title = warning ? presetWarningTitle(warning) : "";
  useEffect(() => {
    if (warning && dialog.current && !dialog.current.open) dialog.current.showModal();
  }, [warning]);
  if (!warning) return null;
  const close = () => answerProjectPresetWarning(dontShow);
  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby="project-preset-warning-title"
      onClose={close}
      onCancel={(event) => {
        event.preventDefault();
        dialog.current?.close();
      }}
    >
      <DialogHeader id="project-preset-warning-title" title={title} close={() => dialog.current?.close()} />
      <div className="dialog-body project-preset-warning">{presetWarningText(warning)}</div>
      <footer className="dialog-footer">
        <label className="check">
          <input type="checkbox" checked={dontShow} onChange={(event) => setDontShow(event.target.checked)} />
          <span>Don't show again</span>
        </label>
        <button
          className="button primary"
          type="button"
          onClick={() => {
            dialog.current?.close();
          }}
        >
          OK
        </button>
      </footer>
    </dialog>
  );
}
