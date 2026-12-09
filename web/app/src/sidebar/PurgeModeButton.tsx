import type { PlaterSession, PurgeMode } from "@ares-slicer/wasm";
import { useEffect, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { invalidatedSlices, useApp } from "../state/store";
import "./flushingVolumes.css";

// PurgeModeDialog.cpp:59, :66, :72.
const LABELS: Record<PurgeMode, string> = { Default: "Standard", Fast: "Fast", Saving: "Prime Saving" };

export function PurgeModeButton({ disabled }: { disabled: boolean }) {
  const plater = useApp((state) => state.plater);
  const selection = useApp((state) => state.presetSelection);
  const pending = useApp((state) => state.printerSelectionPending || state.loadingFile || state.openingStlSession);
  const purge = useApp((state) => state.printerPanel?.purgeMode);
  const [opened, setOpened] = useState<{ plater: PlaterSession; selection: typeof selection; mode: PurgeMode }>();
  const [working, setWorking] = useState(false);
  const [error, setError] = useState<string>();
  if (!purge?.show) return null;
  const current = opened?.plater === plater && opened?.selection === selection ? opened : undefined;
  const open = async () => {
    if (!plater) return;
    setError(undefined);
    setWorking(true);
    try {
      const mode = await plater.purgeMode();
      const state = useApp.getState();
      if (state.plater === plater && state.presetSelection === selection && !state.printerSelectionPending)
        setOpened({ plater, selection, mode });
    } catch (cause) {
      setError(String(cause));
    } finally {
      setWorking(false);
    }
  };
  return (
    <>
      <button
        type="button"
        className="flushing-volumes-button"
        disabled={disabled || pending || working || !plater}
        onClick={() => void open()}
      >
        Purge mode
      </button>
      {error && <span role="alert">{error}</span>}
      {current && !pending && (
        <PurgeModeDialog
          plater={current.plater}
          initial={current.mode}
          options={purge.options}
          onClose={() => setOpened(undefined)}
        />
      )}
    </>
  );
}

function PurgeModeDialog({
  plater,
  initial,
  options,
  onClose,
}: {
  plater: PlaterSession;
  initial: PurgeMode;
  options: readonly PurgeMode[];
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [mode, setMode] = useState(initial);
  const [committing, setCommitting] = useState(false);
  const [error, setError] = useState<string>();
  useEffect(() => dialog.current!.showModal(), []);

  async function confirm() {
    setCommitting(true);
    setError(undefined);
    try {
      if (mode !== initial && (await plater.setPurgeMode(mode)) && useApp.getState().plater === plater)
        useApp.setState(({ slice }) => invalidatedSlices(slice));
      dialog.current?.close();
    } catch (cause) {
      setError(String(cause));
      setCommitting(false);
    }
  }

  return (
    <dialog
      ref={dialog}
      className="dialog"
      aria-labelledby="purge-mode-title"
      onClose={onClose}
      onCancel={(event) => {
        if (committing) event.preventDefault();
      }}
    >
      <DialogHeader
        id="purge-mode-title"
        title="Purge Mode Settings"
        close={() => {
          if (!committing) dialog.current!.close();
        }}
      />
      <div className="dialog-body">
        {options.map((value) => (
          <div key={value}>
            <label>
              <input
                type="radio"
                name="purge-mode"
                checked={mode === value}
                disabled={committing}
                onChange={() => setMode(value)}
              />{" "}
              {LABELS[value]}
            </label>
          </div>
        ))}
        {error && <p role="alert">{error}</p>}
      </div>
      <footer className="dialog-footer">
        <button type="button" className="button" disabled={committing} onClick={() => dialog.current!.close()}>
          Cancel
        </button>
        <button type="button" className="button primary" disabled={committing} onClick={() => void confirm()}>
          Confirm
        </button>
      </footer>
    </dialog>
  );
}
