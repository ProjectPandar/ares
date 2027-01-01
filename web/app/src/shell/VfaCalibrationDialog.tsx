import { useState } from "react";
import { startVfaCalibration } from "../state/calibration";
import { useApp } from "../state/store";
import { resolveVfaCalibration, type VfaAsk } from "../state/vfaCalibration";
import { CalibrationDialog } from "./CalibrationDialog";
import { CalibrationNumber } from "./CalibrationNumber";
import { numeric } from "./calibrationInput";

const SCALE_TOOLTIP =
  "This model is designed around a 0.4 mm nozzle with a 0.2 mm layer height.\n" +
  "When the scaling option is enabled (recommended), it dynamically resizes to match your current nozzle diameter" +
  " and an appropriate layer height, making the test both accurate and easy to read.\n" +
  "Turn scaling off only if you wish to print the reference model exactly as-is.";
const AUTO_ADJUST_TOOLTIP =
  "If the end speed would exceed the filament's maximum volumetric speed, automatically lower the layer " +
  "height (keeping standard values and staying within the machine's limits) to reach it. If even the " +
  "minimum layer height is not enough, lower the end speed instead.";
const WIKI = "https://www.orcaslicer.com/wiki/vfa_calib";

interface Prompt {
  text: string;
  kind: "info" | "confirm";
  resolve: (yes: boolean) => void;
}

/** `VFA_Test_Dlg` (`calib_dlg.cpp:780-1035`), original texts, defaults and validation. */
export function VfaCalibrationDialog() {
  const [start, setStart] = useState("40");
  const [end, setEnd] = useState("200");
  const [step, setStep] = useState("10");
  const [resize, setResize] = useState(true);
  const [autoAdjust, setAutoAdjust] = useState(true);
  const [message, setMessage] = useState<string | null>(null);
  const [prompt, setPrompt] = useState<Prompt | null>(null);
  const close = () => useApp.setState({ calibrationDialog: null });
  const ask: VfaAsk = (text, kind) => new Promise<boolean>((resolve) => setPrompt({ text, kind, resolve }));
  const answer = (yes: boolean) => {
    const current = prompt;
    setPrompt(null);
    current?.resolve(yes);
  };
  const onStart = async () => {
    const startValue = numeric(start);
    const endValue = numeric(end);
    const stepValue = numeric(step);
    if (
      startValue === undefined ||
      endValue === undefined ||
      stepValue === undefined ||
      startValue <= 10 ||
      stepValue <= 0 ||
      endValue < startValue + stepValue
    ) {
      setMessage("Please input valid values:\nstart > 10\nstep >= 0\nend > start + step");
      return;
    }
    const resolved = await resolveVfaCalibration(
      { start: startValue, end: endValue, step: stepValue, vfaLayerHeight: 0, resize },
      autoAdjust,
      ask,
    );
    if (!resolved) return;
    close();
    void startVfaCalibration(resolved);
  };
  return (
    <CalibrationDialog
      id="vfa-calibration-title"
      title="VFA test"
      wiki={WIKI}
      message={message}
      onMessageClose={() => setMessage(null)}
      onOk={() => void onStart()}
    >
      <fieldset className="calibration-group">
        <legend>Settings</legend>
        <CalibrationNumber id="vfa-start" label="Start speed: " unit="mm/s" value={start} onChange={setStart} />
        <CalibrationNumber id="vfa-end" label="End speed: " unit="mm/s" value={end} onChange={setEnd} />
        <CalibrationNumber id="vfa-step" label="Step: " unit="mm/s" value={step} onChange={setStep} />
        <label className="calibration-checkbox" title={SCALE_TOOLTIP}>
          <input type="checkbox" checked={resize} onChange={(event) => setResize(event.target.checked)} />
          Auto-scale for nozzle
        </label>
        <label className="calibration-checkbox" title={AUTO_ADJUST_TOOLTIP}>
          <input type="checkbox" checked={autoAdjust} onChange={(event) => setAutoAdjust(event.target.checked)} />
          Auto-adjust to max volumetric speed
        </label>
      </fieldset>
      {prompt && (
        <div className="calibration-notice" role="alertdialog" aria-label="VFA test">
          <div className="dialog-body">
            <p className="notice warning">{prompt.text}</p>
          </div>
          <footer className="dialog-footer">
            {prompt.kind === "confirm" ? (
              <>
                <button type="button" className="button" onClick={() => answer(false)}>
                  No
                </button>
                <button type="button" className="button primary" onClick={() => answer(true)}>
                  Yes
                </button>
              </>
            ) : (
              <button type="button" className="button primary" onClick={() => answer(true)}>
                OK
              </button>
            )}
          </footer>
        </div>
      )}
    </CalibrationDialog>
  );
}
