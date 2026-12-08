import type { NozzleCountDialog as CountDialog } from "@ares-slicer/wasm";
import { useEffect, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { setNozzleCounts } from "../state/nozzleCount";
import { useApp } from "../state/store";

/**
 * ManualNozzleCountDialog (Widgets/MultiNozzleSync.cpp:105-210): a count choice per shown type, the error
 * core keeps for the choices, and Confirm; the close box ends it without its result.
 */
export function NozzleCountDialog({ opened, onClose }: { opened: CountDialog; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [state, setState] = useState(opened);
  useEffect(() => dialog.current!.showModal(), []);
  const choose = async (volumeType: CountDialog["volumeType"], count: number) => {
    const plater = useApp.getState().plater;
    if (plater) setState(await plater.chooseNozzleCount(state, volumeType, count));
  };
  const confirm = () => {
    dialog.current!.close();
    void setNozzleCounts(state);
  };
  const choices = Array.from({ length: state.max + 1 }, (_, count) => count);
  return (
    <dialog ref={dialog} className="dialog" aria-labelledby="nozzle-count-title" onClose={onClose}>
      <DialogHeader id="nozzle-count-title" title="Set nozzle count" close={() => dialog.current!.close()} />
      <div className="dialog-body">
        <p>Please set nozzle count</p>
        {state.rows.map(({ volumeType, count }) => (
          <label key={volumeType} className="kv-row">
            <span>{volumeType}</span>
            <select
              className="option-select"
              aria-label={volumeType}
              value={count}
              onChange={(event) => void choose(volumeType, Number(event.target.value))}
            >
              {choices.map((choice) => (
                <option key={choice} value={choice}>
                  {choice}
                </option>
              ))}
            </select>
          </label>
        ))}
        {state.error && (
          <p className="notice error" role="alert">
            {state.error}
          </p>
        )}
      </div>
      <footer className="dialog-footer">
        <button className="button primary" disabled={state.error !== null} onClick={confirm}>
          Confirm
        </button>
      </footer>
    </dialog>
  );
}
