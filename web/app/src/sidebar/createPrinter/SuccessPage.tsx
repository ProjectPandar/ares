import { useEffect, useRef } from "react";
import { DialogHeader } from "../../shell/DialogHeader";
import { OrcaIcon } from "../../shell/icons";
import "./createPrinter.css";

export function SuccessPage({ onClose, onPrinterSetting }: { onClose: () => void; onPrinterSetting: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current!.showModal(), []);
  const finish = () => {
    dialog.current?.close();
    onClose();
  };
  return (
    <dialog ref={dialog} className="dialog" aria-labelledby="printer-success-title">
      <DialogHeader id="printer-success-title" title="Printer Created Successfully" close={finish} />
      <div className="dialog-body">
        <p className="success-title create-success-title">
          <OrcaIcon name="create_success" size={24} />
          Printer Created
        </p>
        <p className="success-text">Please go to printer settings to edit your presets</p>
      </div>
      <footer className="dialog-footer">
        <button type="button" className="button" onClick={finish}>
          Cancel
        </button>
        <button type="button" className="button primary" onClick={onPrinterSetting}>
          Printer Setting
        </button>
      </footer>
    </dialog>
  );
}
