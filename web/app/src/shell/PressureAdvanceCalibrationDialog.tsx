import { useEffect, useRef, useState } from "react";
import { startPressureAdvanceCalibration } from "../state/calibration";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";

const EXTRUDER_TYPES = ["DDE", "Bowden"] as const;
const METHODS = ["PA Tower", "PA Line", "PA Pattern"] as const;
const WIKI = "https://www.orcaslicer.com/wiki/pressure_advance_calib";

/** wxTextValidator(wxFILTER_NUMERIC) + ToDouble: optional sign and decimal digits. */
function numeric(text: string): number | undefined {
  const trimmed = text.trim();
  if (!/^-?(?:\d+(?:\.\d*)?|\.\d+)$/.test(trimmed)) return undefined;
  const value = Number(trimmed);
  return Number.isFinite(value) ? value : undefined;
}

/** `PA_Calibration_Dlg` (`calib_dlg.cpp:144-410`), tower method enabled for this slice. */
export function PressureAdvanceCalibrationDialog() {
  const dialog = useRef<HTMLDialogElement>(null);
  const belt = useApp((state) => state.printerPanel?.beltPrinter ?? false);
  const [extruderType, setExtruderType] = useState<(typeof EXTRUDER_TYPES)[number]>("DDE");
  const [method, setMethod] = useState<(typeof METHODS)[number]>("PA Tower");
  const [start, setStart] = useState("0.0");
  const [end, setEnd] = useState("0.1");
  const [step, setStep] = useState("0.002");
  const [message, setMessage] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const close = () => useApp.setState({ calibrationDialog: null });
  useEffect(() => dialog.current!.showModal(), []);
  const resetDefaults = (nextExtruder: (typeof EXTRUDER_TYPES)[number], nextMethod: (typeof METHODS)[number]) => {
    const dde = nextExtruder === "DDE";
    setStart("0.0");
    const bowdenEnd = "1.0";
    setEnd(dde ? (nextMethod === "PA Pattern" ? "0.08" : "0.1") : bowdenEnd);
    const ddeStep = nextMethod === "PA Pattern" ? "0.005" : "0.002";
    setStep(dde ? ddeStep : nextMethod === "PA Pattern" ? "0.05" : "0.02");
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
    setBusy(true);
    void startPressureAdvanceCalibration({ start: startValue, end: endValue, step: stepValue }).finally(() => {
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
              <label key={name} title={name === "PA Tower" ? undefined : disabledTooltip}>
                <input
                  type="radio"
                  name="pa-method"
                  value={name}
                  checked={method === name}
                  disabled={name !== "PA Tower"}
                  onChange={() => {
                    if (name !== "PA Tower") return;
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
            <input id="pa-print-numbers" type="checkbox" checked={false} disabled readOnly />
          </div>
          <div className="calibration-row">
            <label htmlFor="pa-accelerations">Accelerations: </label>
            <input id="pa-accelerations" value="" disabled readOnly />
          </div>
          <div className="calibration-row">
            <label htmlFor="pa-speeds">Speeds: </label>
            <input id="pa-speeds" value="" disabled readOnly />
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
