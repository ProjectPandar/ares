import { useEffect, useState } from "react";
import type { InputShapingDialogInfo } from "@ares-slicer/wasm";
import { startInputShapingCalibration } from "../state/calibration";
import { slicer } from "../state/slicer";
import { editedPrinterOption } from "../state/printerPanel";
import { useApp } from "../state/store";
import { CalibrationDialog } from "./CalibrationDialog";
import { CalibrationNumber, CalibrationNumberPair } from "./CalibrationNumber";
import { numeric } from "./calibrationInput";

const WIKI = "https://www.orcaslicer.com/wiki/input_shaping_calib";
const NOTE_FREQ = "Recommended: Set Damp to 0.\nThis will use the printer's default or saved value.";
const NOTE_DAMP = "Note: Use previously calculated frequencies.";

/** `Input_Shaping_Freq_Test_Dlg` / `Input_Shaping_Damp_Test_Dlg` (`calib_dlg.cpp:1158-1574`). */
export function InputShapingCalibrationDialog({ damping }: { damping: boolean }) {
  const flavor = useApp((state) => editedPrinterOption(state, "gcode_flavor") ?? "");
  const [info, setInfo] = useState<InputShapingDialogInfo | null>(null);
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
  useEffect(() => {
    let current = true;
    void slicer.inputShapingDialogInfo(flavor, damping).then((result) => {
      if (current) setInfo(result);
    });
    return () => {
      current = false;
    };
  }, [flavor, damping]);
  const reprap = info?.reprapFirmware ?? flavor === "reprapfirmware";
  const types = info?.shaperTypes ?? [];
  const onStart = async () => {
    const x = numeric(damping ? dampFreqX : freqStartX) ?? null;
    const xEnd = numeric(damping ? dampFreqX : freqEndX) ?? null;
    const y = numeric(damping ? dampFreqY : freqStartY) ?? null;
    const yEnd = numeric(damping ? dampFreqY : freqEndY) ?? null;
    const start = numeric(damping ? dampStart : damp) ?? null;
    const end = damping ? (numeric(dampEnd) ?? null) : null;
    const error = await slicer.validateInputShaping({
      damping,
      reprap,
      freqStartX: x,
      freqEndX: xEnd,
      freqStartY: reprap ? x : y,
      freqEndY: reprap ? xEnd : yEnd,
      start,
      end,
    });
    if (error) {
      setMessage(error);
      return;
    }
    const selected = types[type] ?? types[0] ?? "Default";
    close();
    if (damping) {
      void startInputShapingCalibration({
        damping: true,
        start: start ?? 0,
        end: end ?? 0,
        freqStartX: x ?? 0,
        freqEndX: x ?? 0,
        freqStartY: reprap ? (x ?? 0) : (y ?? 0),
        freqEndY: reprap ? (x ?? 0) : (y ?? 0),
        shaperType: selected,
        testModel: model,
      });
    } else {
      void startInputShapingCalibration({
        damping: false,
        start: start ?? 0,
        end: 0,
        freqStartX: x ?? 0,
        freqEndX: xEnd ?? 0,
        freqStartY: reprap ? (x ?? 0) : (y ?? 0),
        freqEndY: reprap ? (xEnd ?? 0) : (yEnd ?? 0),
        shaperType: selected,
        testModel: model,
      });
    }
  };
  return (
    <CalibrationDialog
      id={damping ? "input-shaping-damp-title" : "input-shaping-freq-title"}
      title={title}
      wiki={WIKI}
      message={message}
      onMessageClose={() => setMessage(null)}
      onOk={() => void onStart()}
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
        {info && <p className="notice">{info.firmwareNote}</p>}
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
