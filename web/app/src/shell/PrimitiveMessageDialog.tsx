import { useEffect, useRef } from "react";
import { useApp } from "../state/store";

/** Add Primitive refusal alert. */
export function PrimitiveMessageDialog() {
  const message = useApp((state) => state.primitiveMessage);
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
      aria-label="Add Primitive"
      onClose={() => useApp.setState({ primitiveMessage: null })}
    >
      <div className="dialog-body">{message}</div>
      <form method="dialog" className="dialog-footer">
        <button className="button primary">OK</button>
      </form>
    </dialog>
  );
}
