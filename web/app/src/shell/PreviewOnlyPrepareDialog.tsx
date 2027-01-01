import { useEffect, useRef } from "react";
import { previewOnlyPrepareQuestion } from "../state/previewOnly";
import { DialogHeader } from "./DialogHeader";

/** `MainFrame::preview_only_hint` (`MainFrame.cpp:1830-1855`): Yes creates a new project, No stays. */
export function PreviewOnlyPrepareDialog({ file, onNo, onYes }: { file: string; onNo: () => void; onYes: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (dialog.current && !dialog.current.open) dialog.current.showModal();
  }, []);
  return (
    <dialog
      ref={dialog}
      className="dialog"
      role="alertdialog"
      aria-labelledby="preview-only-prepare-title"
      onCancel={(event) => {
        event.preventDefault();
        onNo();
      }}
    >
      <DialogHeader id="preview-only-prepare-title" title="Warning" />
      <div className="dialog-body">{previewOnlyPrepareQuestion(file)}</div>
      <div className="dialog-footer">
        <button type="button" className="button" onClick={onNo}>
          No
        </button>
        <button type="button" className="button primary" onClick={onYes}>
          Yes
        </button>
      </div>
    </dialog>
  );
}
