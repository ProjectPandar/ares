import { useEffect, useRef } from "react";

/** A modal alert with one OK button (`wxMessageBox` / `warning_catcher`). */
export function MessageDialog({
  label,
  message,
  onClose,
}: {
  label: string;
  message: string | null;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (message) dialog.current!.showModal();
  }, [message]);
  if (!message) return null;
  return (
    <dialog ref={dialog} className="dialog" role="alertdialog" aria-label={label} onClose={onClose}>
      <div className="dialog-body" style={{ whiteSpace: "pre-wrap" }}>
        {message}
      </div>
      <div className="dialog-footer">
        <button type="button" className="button primary" onClick={onClose}>
          OK
        </button>
      </div>
    </dialog>
  );
}
