import { useEffect, useRef } from "react";
import { DialogHeader } from "../shell/DialogHeader";

const SUCCESS_TEXT =
  "Please go to filament settings to edit your presets if you need to.\nPlease note that nozzle temperature, hot bed temperature, and maximum volumetric speed each have a significant impact on printing quality. Please set them carefully.";

export function FilamentCreatedDialog({ onClose }: { onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current!.showModal(), []);
  const finish = () => {
    dialog.current?.close();
    onClose();
  };
  return (
    <dialog ref={dialog} className="dialog" aria-labelledby="create-filament-success-title">
      <DialogHeader id="create-filament-success-title" title="Filament Created Successfully" close={finish} />
      <div className="dialog-body">
        <p className="success-title">Filament Created</p>
        <p className="success-text">{SUCCESS_TEXT}</p>
      </div>
      <footer className="dialog-footer">
        <button type="button" className="button primary" onClick={finish}>
          OK
        </button>
      </footer>
    </dialog>
  );
}
