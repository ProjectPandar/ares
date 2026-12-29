import { useEffect, useRef } from "react";
import { useApp } from "../state/store";

/** Change Type refusal (`GUI_ObjectList.cpp:6140`). */
export function PartMessageDialog() {
  const message = useApp((state) => state.partMessage);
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
      aria-label="Change part type"
      onClose={() => useApp.setState({ partMessage: null })}
    >
      <div className="dialog-body">{message}</div>
      <form method="dialog" className="dialog-footer">
        <button className="button primary">OK</button>
      </form>
    </dialog>
  );
}
