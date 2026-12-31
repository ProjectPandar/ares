import { useEffect, useRef, useState } from "react";
import { startMaxFlowCalibration } from "../state/calibration";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";

const WIKI = "https://www.orcaslicer.com/wiki/volumetric_speed_calib";

/** wxTextValidator(wxFILTER_NUMERIC) + ToDouble: optional sign and decimal digits. */
function numeric(text: string): number | undefined {
  const trimmed = text.trim();
  if (!/^-?(?:\d+(?:\.\d*)?|\.\d+)$/.test(trimmed)) return undefined;
  const value = Number(trimmed);
  return Number.isFinite(value) ? value : undefined;
}

/** `MaxVolumetricSpeed_Test_Dlg` (`calib_dlg.cpp:669-773`), original texts and defaults. */
export function MaxFlowCalibrationDialog() {
  const dialog = useRef<HTMLDialogElement>(null);
  const [start, setStart] = useState("5");
  const [end, setEnd] = useState("20");
  const [step, setStep] = useState("0.5");
  const [message, setMessage] = useState<string | null>(null);
  const close = () => useApp.setState({ calibrationDialog: null });
  useEffect(() => dialog.current!.showModal(), []);
  const onStart = () => {
    const startValue = numeric(start);
    const endValue = numeric(end);
    const stepValue = numeric(step);
    if (
      startValue === undefined ||
      endValue === undefined ||
      stepValue === undefined ||
      startValue <= 0 ||
      stepValue <= 0 ||
      endValue < startValue + stepValue
    ) {
      setMessage("Please input valid values:\nstart > 0\nstep >= 0\nend > start + step");
      return;
    }
    close();
    void startMaxFlowCalibration({ start: startValue, end: endValue, step: stepValue });
  };
  return (
    <dialog
      ref={dialog}
      className="dialog temperature-calibration"
      role="dialog"
      aria-labelledby="max-flow-calibration-title"
      onClose={(event) => {
        if (event.target === event.currentTarget) {
          event.stopPropagation();
          close();
        }
      }}
    >
      <DialogHeader id="max-flow-calibration-title" title="Max volumetric speed test" close={close} />
      <div className="dialog-body">
        <fieldset className="calibration-group">
          <legend>Settings</legend>
          <div className="calibration-row">
            <label htmlFor="max-flow-start">Start volumetric speed: </label>
            <input
              id="max-flow-start"
              inputMode="decimal"
              value={start}
              onChange={(event) => setStart(event.target.value)}
            />
            <span>mm³/s</span>
          </div>
          <div className="calibration-row">
            <label htmlFor="max-flow-end">End volumetric speed: </label>
            <input id="max-flow-end" inputMode="decimal" value={end} onChange={(event) => setEnd(event.target.value)} />
            <span>mm³/s</span>
          </div>
          <div className="calibration-row">
            <label htmlFor="max-flow-step">Step: </label>
            <input
              id="max-flow-step"
              inputMode="decimal"
              value={step}
              onChange={(event) => setStep(event.target.value)}
            />
            <span>mm³/s</span>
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
        <button type="button" className="button primary" onClick={onStart}>
          OK
        </button>
      </footer>
      {message && (
        <div className="calibration-notice" role="alertdialog" aria-label="Max volumetric speed test warning">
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
