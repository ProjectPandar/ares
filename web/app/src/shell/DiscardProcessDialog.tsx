import { useEffect, useRef } from "react";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";

export function DiscardProcessDialog() {
  const confirm = useApp((state) => state.confirmProcessDiscard);
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (confirm) dialog.current!.showModal();
  }, [confirm]);
  if (!confirm) return null;
  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby="discard-process-title"
      onClose={() => confirm(dialog.current?.returnValue === "discard")}
    >
      <DialogHeader id="discard-process-title" title="Discard unsaved process changes?" />
      <div className="dialog-body">The selected process preset has unsaved changes.</div>
      <form method="dialog" className="dialog-footer">
        <button className="button" value="cancel">
          Cancel
        </button>
        <button className="button primary" value="discard">
          Discard
        </button>
      </form>
    </dialog>
  );
}
