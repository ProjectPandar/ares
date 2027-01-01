import { useState } from "react";
import { startInputShapingCalibration } from "../state/calibration";
import { useApp } from "../state/store";
import { CalibrationDialog } from "./CalibrationDialog";
import { CalibrationNumber, CalibrationNumberPair } from "./CalibrationNumber";
import { numeric } from "./calibrationInput";

const WIKI = "https://www.orcaslicer.com/wiki/input_shaping_calib";
const SHAPER_TYPES: Record<string, string[]> = {
  klipper: ["Default", "ZV", "MZV", "ZVD", "EI", "2HUMP_EI", "3HUMP_EI"],
  reprapfirmware: ["Default", "MZV", "ZVD", "ZVDD", "ZVDDD", "EI2", "EI3", "DAA"],
  marlin2: ["ZV"],
};
const NOTE_FREQ = "Recommended: Set Damp to 0.\nThis will use the printer's default or saved value.";
const NOTE_DAMP = "Note: Use previously calculated frequencies.";

function shaperTypes(flavor: string): string[] {
  return SHAPER_TYPES[flavor] ?? ["Default"];
}

function firmwareNote(flavor: string, damping: boolean): string {
  switch (flavor) {
    case "marlin":
    case "marlin2":
      return "Marlin version => 2.1.2\nFixed-Time motion not yet implemented.";
    case "klipper":
      return "Klipper version => 0.9.0";
    case "reprapfirmware":
      return "RepRapFirmware version => 3.4.0\nCheck your firmware documentation for supported shaper types.";
    default:
      return damping
        ? "Check firmware compatibility."
        : "Please ensure the selected type is compatible with your firmware version.";
  }
}

/** `Input_Shaping_Freq_Test_Dlg` / `Input_Shaping_Damp_Test_Dlg` (`calib_dlg.cpp:1158-1574`). */
export function InputShapingCalibrationDialog({ damping }: { damping: boolean }) {
  const flavor = useApp((state) => state.printerPanel?.gcodeFlavor ?? "");
  const reprap = flavor === "reprapfirmware";
  const types = shaperTypes(flavor);
  const [model, setModel] = useState(0);
  const [type, setType] = useState(0);
  const [freqStartX, setFreqStartX] = useState("15");
  const [freqEndX, setFreqEndX] = useState("110");
  const [freqStartY, setFreqStartY] = useState("15");
  const [freqEndY, setFreqEndY] = useState("110");
  const [damp, setDamp] = useState("0.150");
  const [dampFreqX, setDampFreqX] = useState("30");
  const [dampFreqY, setDampFreqY] = useState("30");
  const [dampStart, setDampStart] = useState("0.000");
  const [dampEnd, setDampEnd] = useState("0.400");
  const [message, setMessage] = useState<string | null>(null);
  const close = () => useApp.setState({ calibrationDialog: null });
  const title = damping ? "Input shaping Damp test" : "Input shaping Frequency test";
  const onStart = () => {
    if (damping) {
      const x = numeric(dampFreqX);
      const y = reprap ? x : numeric(dampFreqY);
      const start = numeric(dampStart);
      const end = numeric(dampEnd);
      if (x === undefined || y === undefined || start === undefined || end === undefined) {
        setMessage("Please input valid values:\n(0 < Freq < 500)");
        return;
      }
      if (x < 0 || x > 500 || (!reprap && (y < 0 || y > 500))) {
        setMessage("Please input valid values:\n(0 < Freq < 500)");
        return;
      }
      if (start < 0 || end > 1 || start >= end) {
        setMessage("Please input a valid damping factor (0 <= DampingStart < DampingEnd <= 1)");
        return;
      }
      close();
      void startInputShapingCalibration({
        damping: true,
        start,
        end,
        step: 0,
        freqStartX: x,
        freqEndX: x,
        freqStartY: y,
        freqEndY: y,
        shaperType: types[type] ?? types[0],
        testModel: model,
      });
      return;
    }
    const xStart = numeric(freqStartX);
    const xEnd = numeric(freqEndX);
    const yStart = reprap ? xStart : numeric(freqStartY);
    const yEnd = reprap ? xEnd : numeric(freqEndY);
    const dampingFactor = numeric(damp);
    if (
      xStart === undefined ||
      xEnd === undefined ||
      yStart === undefined ||
      yEnd === undefined ||
      dampingFactor === undefined
    ) {
      setMessage("Please input valid values:\n(0 < FreqStart < FreqEnd < 500)");
      return;
    }
    if (
      xStart < 0 ||
      xEnd > 500 ||
      (!reprap && (yStart < 0 || yEnd > 500)) ||
      xStart >= xEnd ||
      (!reprap && yStart >= yEnd)
    ) {
      setMessage("Please input valid values:\n(0 < FreqStart < FreqEnd < 500)");
      return;
    }
    if (dampingFactor < 0 || dampingFactor >= 1) {
      setMessage("Please input a valid damping factor (0 < Damping/zeta factor <= 1)");
      return;
    }
    close();
    void startInputShapingCalibration({
      damping: false,
      start: dampingFactor,
      end: 0,
      step: 0,
      freqStartX: xStart,
      freqEndX: xEnd,
      freqStartY: yStart,
      freqEndY: yEnd,
      shaperType: types[type] ?? types[0],
      testModel: model,
    });
  };
  return (
    <CalibrationDialog
      id={damping ? "input-shaping-damp-title" : "input-shaping-freq-title"}
      title={title}
      wiki={WIKI}
      message={message}
      onMessageClose={() => setMessage(null)}
      onOk={onStart}
    >
      <fieldset className="calibration-group">
        <legend>Test model</legend>
        <div className="calibration-radios">
          {["Ringing Tower", "Fast Tower"].map((label, index) => (
            <label key={label}>
              <input
                type="radio"
                name={damping ? "input-shaping-damp-model" : "input-shaping-freq-model"}
                value={label}
                checked={model === index}
                onChange={() => setModel(index)}
              />
              {label}
            </label>
          ))}
        </div>
      </fieldset>
      <fieldset className="calibration-group">
        <legend>Input shaper type</legend>
        <div className="calibration-radios">
          {types.map((label, index) => (
            <label key={label}>
              <input
                type="radio"
                name={damping ? "input-shaping-damp-type" : "input-shaping-freq-type"}
                value={label}
                checked={type === index}
                onChange={() => setType(index)}
              />
              {label}
            </label>
          ))}
        </div>
        <p className="notice">{firmwareNote(flavor, damping)}</p>
      </fieldset>
      <fieldset className="calibration-group">
        <legend>Frequency settings</legend>
        {damping ? (
          <>
            {reprap ? (
              <CalibrationNumber
                id="input-shaping-damp-freq-x"
                label="Frequency: "
                unit="Hz"
                value={dampFreqX}
                onChange={setDampFreqX}
              />
            ) : (
              <CalibrationNumberPair
                id="input-shaping-damp-freq"
                label="Frequency X / Y: "
                unit="Hz"
                firstLabel="Frequency X"
                first={dampFreqX}
                onFirstChange={setDampFreqX}
                secondLabel="Frequency Y"
                second={dampFreqY}
                onSecondChange={setDampFreqY}
              />
            )}
            <CalibrationNumberPair
              id="input-shaping-damp-range"
              label="Damp (Start / End): "
              firstLabel="Damp start"
              first={dampStart}
              onFirstChange={setDampStart}
              secondLabel="Damp end"
              second={dampEnd}
              onSecondChange={setDampEnd}
            />
            <p className="notice">{NOTE_DAMP}</p>
          </>
        ) : (
          <>
            <CalibrationNumberPair
              id="input-shaping-freq-x"
              label={reprap ? "Frequency (Start / End): " : "X Start / End: "}
              unit="Hz"
              firstLabel={reprap ? "Frequency start" : "X start"}
              first={freqStartX}
              onFirstChange={setFreqStartX}
              secondLabel={reprap ? "Frequency end" : "X end"}
              second={freqEndX}
              onSecondChange={setFreqEndX}
              tooltip={reprap ? "RepRapFirmware uses the same frequency range for both axes." : undefined}
            />
            {!reprap && (
              <CalibrationNumberPair
                id="input-shaping-freq-y"
                label="Y Start / End: "
                unit="Hz"
                firstLabel="Y start"
                first={freqStartY}
                onFirstChange={setFreqStartY}
                secondLabel="Y end"
                second={freqEndY}
                onSecondChange={setFreqEndY}
              />
            )}
            <CalibrationNumber id="input-shaping-freq-damp" label="Damp: " value={damp} onChange={setDamp} />
            <p className="notice">{NOTE_FREQ}</p>
          </>
        )}
      </fieldset>
    </CalibrationDialog>
  );
}
