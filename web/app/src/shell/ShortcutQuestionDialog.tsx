import { useEffect, useRef } from "react";
import { DialogHeader } from "./DialogHeader";

/** The reassign/reset question of KBShortcutsDialog::take_chord_from (KBShortcutsDialog.cpp:350-384). */
export function ShortcutQuestionDialog({
  title,
  message,
  onCancel,
  onConfirm,
}: {
  title: string;
  message: string;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    dialog.current!.showModal();
  }, []);
  return (
    <dialog
      ref={dialog}
      className="dialog shortcut-question"
      aria-labelledby="shortcut-question-title"
      onCancel={(event) => {
        event.preventDefault();
        onCancel();
      }}
    >
      <DialogHeader id="shortcut-question-title" title={title} close={onCancel} />
      <div className="dialog-body">
        <p>{message}</p>
        <div className="shortcut-dialog-actions">
          <button type="button" className="button" onClick={onCancel}>
            Cancel
          </button>
          <button type="button" className="button primary" onClick={onConfirm}>
            OK
          </button>
        </div>
      </div>
    </dialog>
  );
}
