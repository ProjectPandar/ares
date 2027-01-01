import { useState } from "react";
import { startPressureAdvanceCalibration } from "../state/calibration";
import { editedPrinterFlag } from "../state/printerPanel";
import { useApp } from "../state/store";
import { CalibrationDialog } from "./CalibrationDialog";
import { CalibrationNumber } from "./CalibrationNumber";
import { numeric } from "./calibrationInput";

const EXTRUDER_TYPES = ["DDE", "Bowden"] as const;
const METHODS = ["PA Tower", "PA Line", "PA Pattern"] as const;
const WIKI = "https://www.orcaslicer.com/wiki/pressure_advance_calib";

type Method = (typeof METHODS)[number];

const MODES: Record<Method, "tower" | "line" | "pattern"> = {
  "PA Tower": "tower",
  "PA Line": "line",
  "PA Pattern": "pattern",
};

/** `ParseStringValues` (`calib_dlg.cpp:51-58`): comma/space separated positive ints. */
function parseStringValues(text: string): number[] {
  const values: number[] = [];
  for (const token of text.replaceAll(",", " ").split(/\s+/)) {
    if (!token) continue;
    const match = /^[+-]?\d+/.exec(token);
    if (!match) continue;
    const value = Number(match[0]);
    if (value > 0) values.push(value);
  }
  return values;
}

/** `PA_Calibration_Dlg` (`calib_dlg.cpp:144-410`), all three methods. */
export function PressureAdvanceCalibrationDialog() {
  const belt = useApp((state) => editedPrinterFlag(state, "belt_printer"));
  const [extruderType, setExtruderType] = useState<(typeof EXTRUDER_TYPES)[number]>("DDE");
  const [method, setMethod] = useState<Method>("PA Tower");
  const [start, setStart] = useState("0.0");
  const [end, setEnd] = useState("0.1");
  const [step, setStep] = useState("0.002");
  const [printNumbers, setPrintNumbers] = useState(false);
  const [accelerations, setAccelerations] = useState("");
  const [speeds, setSpeeds] = useState("");
  const [message, setMessage] = useState<string | null>(null);
  const close = () => useApp.setState({ calibrationDialog: null });
  const resetDefaults = (nextExtruder: (typeof EXTRUDER_TYPES)[number], nextMethod: Method) => {
    const dde = nextExtruder === "DDE";
    setStart("0.0");
    setEnd(dde ? (nextMethod === "PA Pattern" ? "0.08" : "0.1") : "1.0");
    const ddeStep = nextMethod === "PA Pattern" ? "0.005" : "0.002";
    setStep(dde ? ddeStep : nextMethod === "PA Pattern" ? "0.05" : "0.02");
    setPrintNumbers(nextMethod !== "PA Tower");
  };
  const onStart = () => {
    const startValue = numeric(start);
    const endValue = numeric(end);
    const stepValue = numeric(step);
    if (
      startValue === undefined ||
      endValue === undefined ||
      stepValue === undefined ||
      startValue < 0 ||
      stepValue < 0.001 ||
      endValue < startValue + stepValue
    ) {
      setMessage("Please input valid values:\nStart PA: >= 0.0\nEnd PA: > Start PA\nPA step: >= 0.001");
      return;
    }
    if (belt && method !== "PA Tower") {
      setMessage(
        "PA Line and PA Pattern tests are not enabled yet on belt printers.\nPlease use the PA Tower method instead.",
      );
      return;
    }
    const accelValues = parseStringValues(accelerations);
    const speedValues = parseStringValues(speeds);
    if (accelValues.length > 0 && speedValues.length > 0) {
      const minAccel = Math.min(...accelValues);
      const maxSpeed = Math.max(...speedValues);
      if (minAccel <= maxSpeed) {
        setMessage("Acceleration values must be greater than speed values.\nPlease verify the inputs.");
        return;
      }
    }
    close();
    void startPressureAdvanceCalibration({
      mode: MODES[method],
      start: startValue,
      end: endValue,
      step: stepValue,
      printNumbers,
      accelerations: accelValues,
      speeds: speedValues,
    });
  };
  const disabledTooltip = belt ? "Not enabled yet on belt printers — use the PA Tower method instead." : undefined;
  return (
    <CalibrationDialog
      id="pa-calibration-title"
      title="PA Calibration"
      wiki={WIKI}
      message={message}
      onMessageClose={() => setMessage(null)}
      onOk={onStart}
    >
      <fieldset className="calibration-group">
        <legend>Extruder type</legend>
        <div className="calibration-radios">
          {EXTRUDER_TYPES.map((type) => (
            <label key={type}>
              <input
                type="radio"
                name="pa-extruder-type"
                value={type}
                checked={extruderType === type}
                onChange={() => {
                  setExtruderType(type);
                  resetDefaults(type, method);
                }}
              />
              {type}
            </label>
          ))}
        </div>
      </fieldset>
      <fieldset className="calibration-group">
        <legend>Method</legend>
        <div className="calibration-radios">
          {METHODS.map((name) => (
            <label key={name} title={belt && name !== "PA Tower" ? disabledTooltip : undefined}>
              <input
                type="radio"
                name="pa-method"
                value={name}
                checked={method === name}
                disabled={belt && name !== "PA Tower"}
                onChange={() => {
                  if (belt && name !== "PA Tower") return;
                  setMethod(name);
                  resetDefaults(extruderType, name);
                }}
              />
              {name}
            </label>
          ))}
        </div>
      </fieldset>
      <fieldset className="calibration-group">
        <legend>Settings</legend>
        <CalibrationNumber id="pa-start" label="Start PA: " value={start} onChange={setStart} />
        <CalibrationNumber id="pa-end" label="End PA: " value={end} onChange={setEnd} />
        <CalibrationNumber id="pa-step" label="PA step: " value={step} onChange={setStep} />
        <div className="calibration-row">
          <label htmlFor="pa-print-numbers">Print numbers</label>
          <input
            id="pa-print-numbers"
            type="checkbox"
            checked={printNumbers}
            disabled={method !== "PA Line"}
            onChange={(event) => setPrintNumbers(event.target.checked)}
          />
        </div>
        <div className="calibration-row">
          <label htmlFor="pa-accelerations">Accelerations: </label>
          <input
            id="pa-accelerations"
            value={accelerations}
            disabled={method !== "PA Pattern"}
            title="Comma-separated list of printing accelerations"
            onChange={(event) => setAccelerations(event.target.value)}
          />
        </div>
        <div className="calibration-row">
          <label htmlFor="pa-speeds">Speeds: </label>
          <input
            id="pa-speeds"
            value={speeds}
            disabled={method !== "PA Pattern"}
            title="Comma-separated list of printing speeds"
            onChange={(event) => setSpeeds(event.target.value)}
          />
        </div>
      </fieldset>
    </CalibrationDialog>
  );
}
