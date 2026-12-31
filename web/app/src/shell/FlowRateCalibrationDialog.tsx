import { useEffect, useRef, useState } from "react";
import { startFlowRateCalibration } from "../state/calibration";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";

const TYPES = ["Pass 1 (Coarse)", "Pass 2 (Fine)", "YOLO (Recommended)", "YOLO (Perfectionist)"] as const;
const PATTERNS = [
  { value: "archimedean", label: "Archimedean Chords" },
  { value: "monotonic", label: "Monotonic" },
] as const;
const WIKI = "https://www.orcaslicer.com/wiki/flow_ratio_calib";

/** `FlowRateCalibrationDialog` (`calib_dlg.cpp:1777-1889`), original texts and defaults. */
export function FlowRateCalibrationDialog() {
  const dialog = useRef<HTMLDialogElement>(null);
  const [type, setType] = useState(2);
  const [pattern, setPattern] = useState<"archimedean" | "monotonic">("archimedean");
  const [busy, setBusy] = useState(false);
  const close = () => useApp.setState({ calibrationDialog: null });
  useEffect(() => dialog.current!.showModal(), []);
  const onStart = () => {
    setBusy(true);
    void startFlowRateCalibration({
      linear: type >= 2,
      pass: ((type % 2) + 1) as 1 | 2,
      pattern,
    }).finally(() => {
      setBusy(false);
      close();
    });
  };
  return (
    <dialog
      ref={dialog}
      className="dialog temperature-calibration"
      role="dialog"
      aria-labelledby="flow-rate-calibration-title"
      onClose={(event) => {
        if (event.target === event.currentTarget) {
          event.stopPropagation();
          close();
        }
      }}
    >
      <DialogHeader id="flow-rate-calibration-title" title="Flow Ratio Calibration" close={close} />
      <div className="dialog-body">
        <fieldset className="calibration-group">
          <legend>Calibration Test Type</legend>
          <div className="calibration-radios">
            {TYPES.map((label, index) => (
              <label key={label}>
                <input
                  type="radio"
                  name="flow-rate-type"
                  value={label}
                  checked={type === index}
                  onChange={() => setType(index)}
                />
                {label}
              </label>
            ))}
          </div>
        </fieldset>
        <fieldset className="calibration-group">
          <legend>Settings</legend>
          <div className="calibration-row">
            <label htmlFor="flow-rate-pattern">Top Surface Pattern</label>
            <select
              id="flow-rate-pattern"
              value={pattern}
              onChange={(event) => setPattern(event.target.value as "archimedean" | "monotonic")}
            >
              {PATTERNS.map((item) => (
                <option key={item.value} value={item.value}>
                  {item.label}
                </option>
              ))}
            </select>
          </div>
        </fieldset>
      </div>
      <footer className="dialog-footer">
        <button
          type="button"
          className="button wiki-button"
          title={`Wiki Guide\n${WIKI}`}
          aria-label="Wiki Guide"
          onClick={() => window.open(WIKI, "_blank", "noopener")}
        >
          ?
        </button>
        <button type="button" className="button primary" disabled={busy} onClick={onStart}>
          OK
        </button>
      </footer>
    </dialog>
  );
}
