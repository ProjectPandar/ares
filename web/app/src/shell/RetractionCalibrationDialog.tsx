import { useState } from "react";
import { startRetractionCalibration } from "../state/calibration";
import { useApp } from "../state/store";
import { CalibrationDialog } from "./CalibrationDialog";
import { CalibrationNumber } from "./CalibrationNumber";
import { numeric } from "./calibrationInput";

const WIKI = "https://www.orcaslicer.com/wiki/retraction_calib";

/** `Retraction_Test_Dlg` (`calib_dlg.cpp:1042-1148`), original texts, defaults and validation. */
export function RetractionCalibrationDialog() {
  const [start, setStart] = useState("0");
  const [end, setEnd] = useState("2");
  const [step, setStep] = useState("0.1");
  const [message, setMessage] = useState<string | null>(null);
  const close = () => useApp.setState({ calibrationDialog: null });
  const onStart = () => {
    const startValue = numeric(start);
    const endValue = numeric(end);
    const stepValue = numeric(step);
    if (
      startValue === undefined ||
      endValue === undefined ||
      stepValue === undefined ||
      startValue < 0 ||
      stepValue <= 0 ||
      endValue < startValue + stepValue
    ) {
      setMessage("Please input valid values:\nstart > 0\nstep >= 0\nend > start + step");
      return;
    }
    close();
    void startRetractionCalibration({ start: startValue, end: endValue, step: stepValue });
  };
  return (
    <CalibrationDialog
      id="retraction-calibration-title"
      title="Retraction"
      wiki={WIKI}
      message={message}
      onMessageClose={() => setMessage(null)}
      onOk={onStart}
    >
      <fieldset className="calibration-group">
        <legend>Settings</legend>
        <CalibrationNumber
          id="retraction-start"
          label="Start retraction length: "
          unit="mm"
          value={start}
          onChange={setStart}
        />
        <CalibrationNumber
          id="retraction-end"
          label="End retraction length: "
          unit="mm"
          value={end}
          onChange={setEnd}
        />
        <CalibrationNumber id="retraction-step" label="Step: " unit="mm" value={step} onChange={setStep} />
      </fieldset>
    </CalibrationDialog>
  );
}
