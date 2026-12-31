import { useEffect, useRef } from "react";
import { DialogHeader } from "./DialogHeader";
import { lastBackupAt } from "../state/autoBackup";
import { restartEngine } from "../state/engineRecovery";
import { useApp } from "../state/store";

function restartText(fileName: string | undefined, backup: number | null) {
  if (!fileName) return "Restarting the engine reloads the page.";
  if (backup === null)
    return `Restarting the engine reopens ${fileName} from the original file with the current presets; edits made on the canvas after it was opened, and the undo history, are lost.`;
  const time = new Date(backup).toLocaleTimeString("en-GB", { hour12: false });
  return `Restarting the engine restores ${fileName} from the automatic backup of ${time}; later edits and the undo history are lost.`;
}

/**
 * The HardCrash text with an engine restart: Ares UI without an upstream counterpart, where the user
 * restarts the application (BackgroundSlicingProcess.cpp:110-112).
 */
export function EngineCrashDialog() {
  const crash = useApp((state) => state.engineCrash);
  const fileName = useApp((state) => state.file?.name);
  const backup = lastBackupAt();
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (crash) dialog.current!.showModal();
  }, [crash]);
  if (!crash) return null;
  return (
    <dialog
      ref={dialog}
      className="dialog"
      role="alertdialog"
      aria-labelledby="engine-crash-title"
      onCancel={(event) => event.preventDefault()}
    >
      <DialogHeader id="engine-crash-title" title="Slicing engine failed" />
      <div className="dialog-body">
        <div className="stack">
          <p className="notice error engine-crash-message" data-testid="engine-crash-message" role="alert">
            {crash}
          </p>
          <p>{restartText(fileName, backup)}</p>
        </div>
      </div>
      <footer className="dialog-footer">
        <button className="button primary" onClick={() => void restartEngine()}>
          Restart engine
        </button>
      </footer>
    </dialog>
  );
}
