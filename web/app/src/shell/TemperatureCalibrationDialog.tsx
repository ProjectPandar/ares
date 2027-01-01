import { useState } from "react";
import { startTemperatureCalibration } from "../state/calibration";
import { editedPrinterFlag } from "../state/printerPanel";
import { useApp } from "../state/store";
import { CalibrationDialog } from "./CalibrationDialog";
import { CalibrationNumber } from "./CalibrationNumber";
import { unsigned } from "./calibrationInput";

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

/** `Temp_Calibration_Dlg` (`calib_dlg.cpp:430-665`), original texts, defaults and validation. */
export function TemperatureCalibrationDialog() {
  const belt = useApp((state) => editedPrinterFlag(state, "belt_printer"));
  const [filamentType, setFilamentType] = useState<(typeof FILAMENT_TYPES)[number]>("PLA");
  const [testModel, setTestModel] = useState<"Standard" | "Overhang">("Standard");
  const [start, setStart] = useState("230");
  const [end, setEnd] = useState("190");
  const [resize, setResize] = useState(true);
  const [message, setMessage] = useState<string | null>(null);
  const close = () => useApp.setState({ calibrationDialog: null });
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
    close();
    void startTemperatureCalibration({
      start: startValue,
      end: endValue,
      resize,
      testModel: testModel === "Overhang" ? 1 : 0,
    });
  };
  return (
    <CalibrationDialog
      id="temperature-calibration-title"
      title="Temperature calibration"
      wiki={WIKI}
      message={message}
      onMessageClose={() => setMessage(null)}
      onOk={onStart}
    >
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
        <CalibrationNumber
          id="temperature-start"
          label="Start temp: "
          unit="℃"
          inputMode="numeric"
          value={start}
          onChange={setStart}
          onBlur={() => validateOnBlur(start, setStart)}
        />
        <CalibrationNumber
          id="temperature-end"
          label="End temp: "
          unit="℃"
          inputMode="numeric"
          value={end}
          onChange={setEnd}
          onBlur={() => validateOnBlur(end, setEnd)}
        />
        <CalibrationNumber
          id="temperature-step"
          label="Temp step: "
          unit="℃"
          value="5"
          onChange={() => {}}
          disabled
          readOnly
        />
        <label className="calibration-checkbox" title={SCALE_TOOLTIP}>
          <input type="checkbox" checked={resize} onChange={(event) => setResize(event.target.checked)} />
          Auto-scale for nozzle
        </label>
      </fieldset>
    </CalibrationDialog>
  );
}
