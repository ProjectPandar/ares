import { type ReactNode, useEffect, useRef } from "react";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";

interface CalibrationDialogProps {
  id: string;
  title: string;
  wiki: string;
  message?: string | null;
  onMessageClose?: () => void;
  onOk: () => void;
  children: ReactNode;
}

/** The shared calibration `<dialog>`: header, body, wiki/OK footer and warning notice. */
export function CalibrationDialog({
  id,
  title,
  wiki,
  message,
  onMessageClose,
  onOk,
  children,
}: CalibrationDialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const close = () => useApp.setState({ calibrationDialog: null });
  useEffect(() => dialog.current!.showModal(), []);
  return (
    <dialog
      ref={dialog}
      className="dialog temperature-calibration"
      role="dialog"
      aria-labelledby={id}
      onClose={(event) => {
        if (event.target === event.currentTarget) {
          event.stopPropagation();
          close();
        }
      }}
    >
      <DialogHeader id={id} title={title} close={close} />
      <div className="dialog-body">{children}</div>
      <footer className="dialog-footer">
        <button
          type="button"
          className="button wiki-button"
          title={`Wiki Guide\n${wiki}`}
          aria-label="Wiki Guide"
          onClick={() => window.open(wiki, "_blank", "noopener")}
        >
          ?
        </button>
        <button type="button" className="button primary" onClick={onOk}>
          OK
        </button>
      </footer>
      {message && (
        <div className="calibration-notice" role="alertdialog" aria-label={`${title} warning`}>
          <div className="dialog-body">
            <p className="notice warning">{message}</p>
          </div>
          <footer className="dialog-footer">
            <button type="button" className="button primary" onClick={onMessageClose}>
              OK
            </button>
          </footer>
        </div>
      )}
    </dialog>
  );
}
