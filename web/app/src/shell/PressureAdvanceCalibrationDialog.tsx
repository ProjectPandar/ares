import { useEffect, useRef, useState } from "react";
import { startPressureAdvanceCalibration } from "../state/calibration";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";

const EXTRUDER_TYPES = ["DDE", "Bowden"] as const;
const METHODS = ["PA Tower", "PA Line", "PA Pattern"] as const;
const WIKI = "https://www.orcaslicer.com/wiki/pressure_advance_calib";

type Method = (typeof METHODS)[number];

const MODES: Record<Method, "tower" | "line" | "pattern"> = {
  "PA Tower": "tower",
  "PA Line": "line",
  "PA Pattern": "pattern",
};

/** wxTextValidator(wxFILTER_NUMERIC) + ToDouble: optional sign and decimal digits. */
function numeric(text: string): number | undefined {
  const trimmed = text.trim();
  if (!/^-?(?:\d+(?:\.\d*)?|\.\d+)$/.test(trimmed)) return undefined;
  const value = Number(trimmed);
  return Number.isFinite(value) ? value : undefined;
}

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
  const dialog = useRef<HTMLDialogElement>(null);
  const belt = useApp((state) => state.printerPanel?.beltPrinter ?? false);
  const [extruderType, setExtruderType] = useState<(typeof EXTRUDER_TYPES)[number]>("DDE");
  const [method, setMethod] = useState<Method>("PA Tower");
  const [start, setStart] = useState("0.0");
  const [end, setEnd] = useState("0.1");
  const [step, setStep] = useState("0.002");
  const [printNumbers, setPrintNumbers] = useState(false);
  const [accelerations, setAccelerations] = useState("");
  const [speeds, setSpeeds] = useState("");
  const [message, setMessage] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const close = () => useApp.setState({ calibrationDialog: null });
  useEffect(() => dialog.current!.showModal(), []);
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
    setBusy(true);
    void startPressureAdvanceCalibration({
      mode: MODES[method],
      start: startValue,
      end: endValue,
      step: stepValue,
      printNumbers,
      accelerations: accelValues,
      speeds: speedValues,
    }).finally(() => {
      setBusy(false);
      close();
    });
  };
  const disabledTooltip = belt ? "Not enabled yet on belt printers — use the PA Tower method instead." : undefined;
  return (
    <dialog
      ref={dialog}
      className="dialog temperature-calibration"
      role="dialog"
      aria-labelledby="pa-calibration-title"
      onClose={(event) => {
        if (event.target === event.currentTarget) {
          event.stopPropagation();
          close();
        }
      }}
    >
      <DialogHeader id="pa-calibration-title" title="PA Calibration" close={close} />
      <div className="dialog-body">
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
          <div className="calibration-row">
            <label htmlFor="pa-start">Start PA: </label>
            <input id="pa-start" inputMode="decimal" value={start} onChange={(event) => setStart(event.target.value)} />
          </div>
          <div className="calibration-row">
            <label htmlFor="pa-end">End PA: </label>
            <input id="pa-end" inputMode="decimal" value={end} onChange={(event) => setEnd(event.target.value)} />
          </div>
          <div className="calibration-row">
            <label htmlFor="pa-step">PA step: </label>
            <input id="pa-step" inputMode="decimal" value={step} onChange={(event) => setStep(event.target.value)} />
          </div>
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
      {message && (
        <div className="calibration-notice" role="alertdialog" aria-label="PA Calibration warning">
          <div className="dialog-body">
            <p className="notice warning">{message}</p>
          </div>
          <footer className="dialog-footer">
            <button type="button" className="button primary" onClick={() => setMessage(null)}>
              OK
            </button>
          </footer>
        </div>
      )}
    </dialog>
  );
}
