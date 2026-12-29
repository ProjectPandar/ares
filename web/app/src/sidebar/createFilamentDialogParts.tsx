import { useEffect, useRef } from "react";
import { DialogHeader } from "../shell/DialogHeader";

const SUCCESS_TEXT =
  "Please go to filament settings to edit your presets if you need to.\nPlease note that nozzle temperature, hot bed temperature, and maximum volumetric speed each have a significant impact on printing quality. Please set them carefully.";

export function localTimestamp() {
  const now = new Date();
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${now.getFullYear()}_${pad(now.getMonth() + 1)}_${pad(now.getDate())}_${pad(now.getHours())}_${pad(now.getMinutes())}_${pad(now.getSeconds())}`;
}

export function FilamentCreatedDialog({ onClose, onCreated }: { onClose: () => void; onCreated?: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current!.showModal(), []);
  return (
    <dialog ref={dialog} className="dialog" aria-labelledby="create-filament-success-title">
      <DialogHeader
        id="create-filament-success-title"
        title="Filament Created Successfully"
        close={() => {
          dialog.current?.close();
          onCreated?.();
          onClose();
        }}
      />
      <div className="dialog-body">
        <p style={{ fontWeight: 600 }}>Filament Created</p>
        <p style={{ whiteSpace: "pre-line" }}>{SUCCESS_TEXT}</p>
      </div>
      <footer className="dialog-footer">
        <button
          type="button"
          className="button primary"
          onClick={() => {
            dialog.current?.close();
            onCreated?.();
            onClose();
          }}
        >
          OK
        </button>
      </footer>
    </dialog>
  );
}
