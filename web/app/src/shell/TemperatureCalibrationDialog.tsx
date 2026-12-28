import { useEffect, useRef, useState } from "react";
import { startTemperatureCalibration } from "../state/calibration";
import { useApp } from "../state/store";
import { DialogHeader } from "./DialogHeader";

const FILAMENT_TYPES = ["PLA", "ABS/ASA", "PETG", "PCTG", "TPU", "PA-CF", "PET-CF", "Custom"] as const;
const RANGES: Record<(typeof FILAMENT_TYPES)[number], [number, number]> = {
  PLA: [230, 190],
  "ABS/ASA": [270, 230],
  PETG: [250, 230],
  PCTG: [280, 240],
  TPU: [240, 210],
  "PA-CF": [320, 280],
  "PET-CF": [320, 280],
  Custom: [230, 190],
};
const SCALE_TOOLTIP =
  "This model is designed around a 0.4 mm nozzle with a 0.2 mm layer height.\n" +
  "When the scaling option is enabled (recommended), it dynamically resizes to match your current nozzle diameter" +
  " and an appropriate layer height, making the test both accurate and easy to read.\n" +
  "Turn scaling off only if you wish to print the reference model exactly as-is.";
const WIKI = "https://www.orcaslicer.com/wiki/temp_calib";

/** Read an unsigned decimal like wxTextValidator(wxFILTER_NUMERIC) + ToULong. */
function unsigned(text: string): number | undefined {
  const trimmed = text.trim();
  if (!/^\d+$/.test(trimmed)) return undefined;
  const value = Number(trimmed);
  return Number.isSafeInteger(value) ? value : undefined;
}

/** `Temp_Calibration_Dlg` (`calib_dlg.cpp:430-665`), original texts, defaults and validation. */
export function TemperatureCalibrationDialog() {
  const dialog = useRef<HTMLDialogElement>(null);
  const belt = useApp((state) => state.printerPanel?.beltPrinter ?? false);
  const [filamentType, setFilamentType] = useState<(typeof FILAMENT_TYPES)[number]>("PLA");
  const [testModel, setTestModel] = useState<"Standard" | "Overhang">("Standard");
  const [start, setStart] = useState("230");
  const [end, setEnd] = useState("190");
  const [resize, setResize] = useState(true);
  const [message, setMessage] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const close = () => useApp.setState({ calibrationDialog: null });
  useEffect(() => dialog.current!.showModal(), []);
  const changeFilament = (value: (typeof FILAMENT_TYPES)[number]) => {
    setFilamentType(value);
    const [nextStart, nextEnd] = RANGES[value];
    setStart(String(nextStart));
    setEnd(String(nextEnd));
  };
  const validateOnBlur = (value: string, apply: (next: string) => void) => {
    const parsed = unsigned(value);
    if (parsed === undefined) return;
    let next = parsed;
    if (next < 155 || next > 500) {
      setMessage("Supported range: 170℃ - 500℃");
      next = next > 500 ? 500 : 155;
    }
    next = Math.floor(next / 5) * 5;
    apply(String(next));
  };
  const onStart = () => {
    const startValue = unsigned(start);
    const endValue = unsigned(end);
    if (
      startValue === undefined ||
      endValue === undefined ||
      startValue > 500 ||
      endValue < 155 ||
      endValue > startValue - 5
    ) {
      setMessage("Please input valid values:\nStart temp: <= 500\nEnd temp: >= 155\nStart temp >= End temp + 5");
      return;
    }
    setBusy(true);
    void startTemperatureCalibration({
      start: startValue,
      end: endValue,
      resize,
      testModel: testModel === "Overhang" ? 1 : 0,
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
      aria-labelledby="temperature-calibration-title"
      onClose={(event) => {
        if (event.target === event.currentTarget) {
          event.stopPropagation();
          close();
        }
      }}
    >
      <DialogHeader id="temperature-calibration-title" title="Temperature calibration" close={close} />
      <div className="dialog-body">
        <fieldset className="calibration-group">
          <legend>Filament type</legend>
          <div className="calibration-radios">
            {FILAMENT_TYPES.map((type) => (
              <label key={type}>
                <input
                  type="radio"
                  name="temperature-filament-type"
                  value={type}
                  checked={filamentType === type}
                  onChange={() => changeFilament(type)}
                />
                {type}
              </label>
            ))}
          </div>
        </fieldset>
        {belt && (
          <fieldset className="calibration-group">
            <legend>Test model</legend>
            <div className="calibration-radios">
              {(["Standard", "Overhang"] as const).map((model) => (
                <label key={model}>
                  <input
                    type="radio"
                    name="temperature-test-model"
                    value={model}
                    checked={testModel === model}
                    onChange={() => setTestModel(model)}
                  />
                  {model}
                </label>
              ))}
            </div>
          </fieldset>
        )}
        <fieldset className="calibration-group">
          <legend>Settings</legend>
          <div className="calibration-row">
            <label htmlFor="temperature-start">Start temp: </label>
            <input
              id="temperature-start"
              inputMode="numeric"
              value={start}
              onChange={(event) => setStart(event.target.value)}
              onBlur={() => validateOnBlur(start, setStart)}
            />
            <span>℃</span>
          </div>
          <div className="calibration-row">
            <label htmlFor="temperature-end">End temp: </label>
            <input
              id="temperature-end"
              inputMode="numeric"
              value={end}
              onChange={(event) => setEnd(event.target.value)}
              onBlur={() => validateOnBlur(end, setEnd)}
            />
            <span>℃</span>
          </div>
          <div className="calibration-row">
            <label htmlFor="temperature-step">Temp step: </label>
            <input id="temperature-step" value="5" disabled readOnly />
            <span>℃</span>
          </div>
          <label className="calibration-checkbox" title={SCALE_TOOLTIP}>
            <input type="checkbox" checked={resize} onChange={(event) => setResize(event.target.checked)} />
            Auto-scale for nozzle
          </label>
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
        <div className="calibration-notice" role="alertdialog" aria-label="Temperature calibration warning">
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
