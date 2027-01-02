import type { RammingEdit, RammingView } from "@ares-slicer/wasm";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { DialogHeader } from "../shell/DialogHeader";
import { OrcaIcon } from "../shell/icons";
import { MessageDialog } from "../shell/PartMessageDialog";
import { slicer } from "../state/slicer";
import { RammingChart } from "./RammingChart";
import "./ramming.css";

const WARNING =
  "Ramming denotes the rapid extrusion just before a tool change in a single-extruder MM printer. Its purpose is to " +
  "properly shape the end of the unloaded filament so it does not prevent insertion of the new filament and can itself " +
  "be reinserted later. This phase is important and different materials can require different extrusion speeds to get " +
  "the good shape. For this reason, the extrusion rates during ramming are adjustable.\n\nThis is an expert-level " +
  "setting, incorrect adjustment will likely lead to jams, extruder wheel grinding into filament etc.";

const CTRL = /Mac|iP(hone|ad)/.test(navigator.platform) ? "⌘" : "Ctrl";

/** `SpinInput`: the arrows, the value and its unit; without `typed` only the arrows change it. */
function Spin({
  label,
  unit,
  value,
  min,
  max,
  step = 1,
  typed = true,
  onChange,
}: {
  label: string;
  unit: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  typed?: boolean;
  onChange?: (value: number) => void;
}) {
  const [text, setText] = useState<string | null>(null);
  const change = (next: number) => {
    const limited = Math.min(max, Math.max(min, next));
    if (limited !== value) onChange?.(limited);
  };
  const commit = () => {
    if (text !== null && /^\d+$/.test(text)) change(Number(text));
    setText(null);
  };
  return (
    <div className="ramming-spin">
      <span>{label}</span>
      <span className="ramming-spin-box">
        <button
          type="button"
          tabIndex={-1}
          aria-label={`Increase ${label}`}
          disabled={!onChange}
          onClick={() => change(value + step)}
        >
          <OrcaIcon name="spin_inc" size={12} />
        </button>
        <button
          type="button"
          tabIndex={-1}
          aria-label={`Decrease ${label}`}
          disabled={!onChange}
          onClick={() => change(value - step)}
        >
          <OrcaIcon name="spin_dec" size={12} />
        </button>
        <input
          type="text"
          inputMode="numeric"
          role="spinbutton"
          aria-label={label}
          aria-valuemin={min}
          aria-valuemax={max}
          aria-valuenow={value}
          disabled={!onChange}
          readOnly={!typed}
          value={text ?? value}
          onChange={(event) => setText(event.target.value)}
          onBlur={commit}
          onKeyDown={(event) => {
            if (event.key === "Enter") commit();
            else if (event.key === "ArrowUp") change(value + step);
            else if (event.key === "ArrowDown") change(value - step);
            else return;
            event.preventDefault();
          }}
        />
        <span>{unit}</span>
      </span>
    </div>
  );
}

/** "Ramming customization" (`WipeTowerDialog.cpp:65-236`); `onAccept` receives the text OK stores. */
export function RammingDialog({
  parameters,
  onAccept,
  onClose,
}: {
  parameters: string;
  onAccept: (text: string) => void;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const latest = useRef<Promise<RammingView> | null>(null);
  const [view, setView] = useState<RammingView | null>(null);
  const [warning, setWarning] = useState<string | null>(WARNING);
  // Before the effect of the warning, which opens on top (`WipeTowerDialog.cpp:87-94`).
  useLayoutEffect(() => {
    if (!dialog.current!.open) dialog.current!.showModal();
  }, []);
  useEffect(() => {
    latest.current = slicer.openRamming(parameters);
    void latest.current.then(setView);
  }, [parameters]);
  const edit = (change: RammingEdit) => {
    latest.current = latest.current!.then(({ state }) => slicer.editRamming(state, change));
    void latest.current.then(setView);
  };
  const close = () => dialog.current?.close();
  const accept = async () => {
    const { text } = await latest.current!;
    onAccept(text);
    close();
  };
  return (
    <dialog
      ref={dialog}
      className="dialog ramming-dialog"
      aria-labelledby="ramming-title"
      onClose={(event) => {
        event.stopPropagation();
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <DialogHeader id="ramming-title" title="Ramming customization" close={close} />
      <div className="dialog-body ramming-body">
        {view && (
          <>
            <div>
              <RammingChart
                state={view.state}
                line={view.line}
                onDrag={(point, speed, constant) => edit({ kind: "drag", point, speed, constant })}
              />
              <p>{`For constant flow rate, hold ${CTRL} while dragging.`}</p>
            </div>
            <div>
              <h2>Total ramming</h2>
              <Spin
                label="Time"
                unit="ms"
                value={view.state.samples * 250}
                min={0}
                max={5000}
                step={250}
                typed={false}
                onChange={(milliseconds) => edit({ kind: "time", milliseconds })}
              />
              <Spin label="Volume" unit="mm³" value={Math.trunc(view.volume)} min={0} max={10000} />
              <h2>Ramming line</h2>
              <Spin
                label="Width"
                unit="%"
                value={Math.trunc(view.state.width)}
                min={10}
                max={300}
                onChange={(percent) => edit({ kind: "width", percent })}
              />
              <Spin
                label="Spacing"
                unit="%"
                value={Math.trunc(view.state.spacing)}
                min={10}
                max={300}
                onChange={(percent) => edit({ kind: "spacing", percent })}
              />
            </div>
          </>
        )}
      </div>
      <footer className="dialog-footer">
        <button className="button" type="button" onClick={close}>
          Cancel
        </button>
        <button className="button primary" type="button" disabled={!view} onClick={() => void accept()}>
          OK
        </button>
      </footer>
      <MessageDialog label="Warning" message={warning} onClose={() => setWarning(null)} />
    </dialog>
  );
}
