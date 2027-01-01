import { useEffect, useState } from "react";
import type { CorneringDialogInfo } from "@ares-slicer/wasm";
import { startCorneringCalibration } from "../state/calibration";
import { editedPrinterNumber, editedPrinterOption } from "../state/printerPanel";
import { slicer } from "../state/slicer";
import { useApp } from "../state/store";
import { CalibrationDialog } from "./CalibrationDialog";
import { CalibrationNumber } from "./CalibrationNumber";
import { numeric } from "./calibrationInput";

const WIKI = "https://www.orcaslicer.com/wiki/cornering_calib";

/** `Cornering_Test_Dlg` (`calib_dlg.cpp:1584-1770`). */
export function CorneringCalibrationDialog() {
  const flavor = useApp((state) => editedPrinterOption(state, "gcode_flavor") ?? "");
  const maxJunctionDeviation = useApp((state) => editedPrinterNumber(state, "machine_max_junction_deviation") ?? 0);
  const [info, setInfo] = useState<CorneringDialogInfo | null>(null);
  const [model, setModel] = useState(0);
  const [start, setStart] = useState("");
  const [end, setEnd] = useState("");
  const [message, setMessage] = useState<string | null>(null);
  const [warning, setWarning] = useState(false);
  const close = () => useApp.setState({ calibrationDialog: null });
  useEffect(() => {
    let current = true;
    void slicer.corneringDialogInfo(flavor, maxJunctionDeviation).then((result) => {
      if (!current) return;
      setInfo(result);
      setStart(result.start);
      setEnd(result.end);
    });
    return () => {
      current = false;
    };
  }, [flavor, maxJunctionDeviation]);
  const begin = (startValue: number, endValue: number) => {
    close();
    void startCorneringCalibration({ start: startValue, end: endValue, testModel: model });
  };
  const onStart = async () => {
    const startValue = numeric(start) ?? null;
    const endValue = numeric(end) ?? null;
    const result = await slicer.validateCornering({
      flavor,
      maxJunctionDeviation,
      start: startValue,
      end: endValue,
    });
    if (result.error) {
      setWarning(false);
      setMessage(result.error);
      return;
    }
    if (result.warning) {
      setWarning(true);
      setMessage(result.warning);
      return;
    }
    begin(startValue ?? 0, endValue ?? 0);
  };
  return (
    <CalibrationDialog
      id="cornering-title"
      title="Cornering test"
      wiki={WIKI}
      message={message}
      onMessageClose={() => {
        const proceed = warning && message !== null;
        setMessage(null);
        setWarning(false);
        if (proceed) begin(numeric(start) ?? 0, numeric(end) ?? 0);
      }}
      onOk={() => void onStart()}
    >
      <fieldset className="calibration-group">
        <legend>Test model</legend>
        <div className="calibration-radios">
          {["Ringing Tower", "Fast Tower", "SCV-V2"].map((label, index) => (
            <label key={label}>
              <input
                type="radio"
                name="cornering-model"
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
        <legend>Cornering settings</legend>
        <CalibrationNumber id="cornering-start" label="Start: " unit={info?.units} value={start} onChange={setStart} />
        <CalibrationNumber id="cornering-end" label="End: " unit={info?.units} value={end} onChange={setEnd} />
        {info && (
          <>
            <p className="notice">{info.note}</p>
            {info.secondaryNote && <p className="notice">{info.secondaryNote}</p>}
          </>
        )}
      </fieldset>
    </CalibrationDialog>
  );
}
