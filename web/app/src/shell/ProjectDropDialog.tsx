import { useEffect, useRef, useState } from "react";

/**
 * `ProjectDropDialog` (`Plater.cpp:18656-18810`): asks whether a 3MF opens as a
 * project or adds geometry; geometry is selected first (`m_action(2)`).
 */
export function ProjectDropDialog({
  filename,
  onPick,
  onClose,
}: {
  filename: string;
  onPick: (strategy: number) => void;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [geometry, setGeometry] = useState(true);
  useEffect(() => dialog.current!.showModal(), []);
  const dismiss = () => {
    dialog.current!.close();
    onClose();
  };
  const pick = () => {
    dialog.current!.close();
    onPick(geometry ? 4 : 30);
  };
  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby="project-drop-title"
      onCancel={(event) => {
        event.preventDefault();
        dismiss();
      }}
    >
      <header className="shortcuts-header">
        <h2 id="project-drop-title">Drop project file</h2>
        <button className="bar-button" aria-label="Close" onClick={dismiss}>
          ×
        </button>
      </header>
      <div className="dialog-body">
        <p>Please select an action</p>
        <p className="vendor-item">{filename}</p>
        <label className="check">
          <input type="radio" name="project-drop-action" checked={!geometry} onChange={() => setGeometry(false)} />
          <span>Open as project</span>
        </label>
        <label className="check">
          <input type="radio" name="project-drop-action" checked={geometry} onChange={() => setGeometry(true)} />
          <span>Import geometry only</span>
        </label>
      </div>
      <footer className="dialog-footer">
        <button className="button" onClick={dismiss}>
          Cancel
        </button>
        <button className="button primary" onClick={pick}>
          OK
        </button>
      </footer>
    </dialog>
  );
}
