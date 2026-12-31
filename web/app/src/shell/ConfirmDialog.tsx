import { useEffect, useRef } from "react";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";

/** Yes/No warning dialog (`warning_catcher` / `WarningDialog`). */
export function ConfirmDialog() {
  const dialogState = useApp((state) => state.confirmDialog);
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (dialogState && dialog.current && !dialog.current.open) dialog.current.showModal();
  }, [dialogState]);
  if (!dialogState) return null;
  const answer = (confirmed: boolean) => {
    const current = useApp.getState().confirmDialog;
    dialog.current?.close();
    current?.resolve(confirmed);
  };
  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby="confirm-title"
      onClose={() => {
        if (useApp.getState().confirmDialog) dialogState.resolve(false);
      }}
      onCancel={(event) => {
        event.preventDefault();
        answer(false);
      }}
    >
      <DialogHeader id="confirm-title" title={dialogState.title} close={() => answer(false)} />
      <div className="dialog-body" style={{ whiteSpace: "pre-wrap" }}>
        {dialogState.text}
      </div>
      <form method="dialog" className="dialog-footer">
        <button type="button" className="button" onClick={() => answer(false)}>
          No
        </button>
        <button type="button" className="button primary" onClick={() => answer(true)}>
          Yes
        </button>
      </form>
    </dialog>
  );
}
