import { useEffect, useRef } from "react";
import { useApp } from "../state/store";

/** Split refusal `wxMessageBox` / `warning_catcher` message. */
export function SplitMessageDialog() {
  const message = useApp((state) => state.splitMessage);
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (message) dialog.current!.showModal();
  }, [message]);
  if (!message) return null;
  return (
    <dialog
      ref={dialog}
      className="dialog"
      role="alertdialog"
      aria-label="Split"
      onClose={() => useApp.setState({ splitMessage: null })}
    >
      <div className="dialog-body">{message}</div>
      <form method="dialog" className="dialog-footer">
        <button className="button primary">OK</button>
      </form>
    </dialog>
  );
}
