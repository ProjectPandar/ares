import { useEffect, useRef } from "react";
import { useApp } from "../state/store";

/** The failed-export message window (`Plater.cpp:19835,19967,19977`). */
export function PublishErrorDialog() {
  const message = useApp((state) => state.publishError);
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (message && dialog.current && !dialog.current.open) dialog.current.showModal();
  }, [message]);
  if (!message) return null;
  const close = () => useApp.setState({ publishError: null });
  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-label="Publish"
      onCancel={(event) => {
        event.preventDefault();
        close();
      }}
    >
      <h2 className="publish-error-title">Publish</h2>
      <p className="publish-error-message" style={{ whiteSpace: "pre-line" }}>
        {message}
      </p>
      <footer className="dialog-footer">
        <button type="button" className="button primary" onClick={close}>
          OK
        </button>
      </footer>
    </dialog>
  );
}
