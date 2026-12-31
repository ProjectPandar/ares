import { useState } from "react";
import { startFlowRateCalibration } from "../state/calibration";
import { useApp } from "../state/store";
import { CalibrationDialog } from "./CalibrationDialog";

const TYPES = ["Pass 1 (Coarse)", "Pass 2 (Fine)", "YOLO (Recommended)", "YOLO (Perfectionist)"] as const;
const PATTERNS = [
  { value: "archimedean", label: "Archimedean Chords" },
  { value: "monotonic", label: "Monotonic" },
] as const;
const WIKI = "https://www.orcaslicer.com/wiki/flow_ratio_calib";

/** `FlowRateCalibrationDialog` (`calib_dlg.cpp:1777-1889`), original texts and defaults. */
export function FlowRateCalibrationDialog() {
  const [type, setType] = useState(2);
  const [pattern, setPattern] = useState<"archimedean" | "monotonic">("archimedean");
  const close = () => useApp.setState({ calibrationDialog: null });
  const onStart = () => {
    close();
    void startFlowRateCalibration({
      linear: type >= 2,
      pass: ((type % 2) + 1) as 1 | 2,
      pattern,
    });
  };
  return (
    <CalibrationDialog id="flow-rate-calibration-title" title="Flow Ratio Calibration" wiki={WIKI} onOk={onStart}>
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
    </CalibrationDialog>
  );
}
