import { useEffect, useRef } from "react";

/** Plater::load_files project/geometry choice; no import occurs before the user chooses. */
export function ThreeMfImportDialog({
  filename,
  onPick,
  onClose,
}: {
  filename: string;
  onPick: (strategy: number) => void;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current!.showModal(), []);
  const dismiss = () => {
    dialog.current!.close();
    onClose();
  };
  return (
    <dialog
      ref={dialog}
      className="shortcuts-dialog"
      aria-labelledby="three-mf-title"
      onCancel={(event) => {
        event.preventDefault();
        dismiss();
      }}
    >
      <header className="shortcuts-header">
        <h2 id="three-mf-title">Load 3MF</h2>
        <button className="bar-button" aria-label="Close" onClick={dismiss}>
          ×
        </button>
      </header>
      <p className="vendor-item">{filename}</p>
      <p className="vendor-item">
        Open project settings, or import geometry with the current printer, process and filament.
      </p>
      <footer className="vendor-footer">
        <button className="side-button" onClick={dismiss}>
          Cancel
        </button>
        <button className="side-button" onClick={() => onPick(4)}>
          Import geometry only
        </button>
        <button className="side-button" onClick={() => onPick(30)}>
          Open as project
        </button>
      </footer>
    </dialog>
  );
}
