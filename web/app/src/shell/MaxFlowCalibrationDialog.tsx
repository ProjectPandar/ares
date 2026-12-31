import { useState } from "react";
import { startMaxFlowCalibration } from "../state/calibration";
import { useApp } from "../state/store";
import { CalibrationDialog } from "./CalibrationDialog";
import { CalibrationNumber } from "./CalibrationNumber";
import { numeric } from "./calibrationInput";

const WIKI = "https://www.orcaslicer.com/wiki/volumetric_speed_calib";

/** `MaxVolumetricSpeed_Test_Dlg` (`calib_dlg.cpp:669-773`), original texts and defaults. */
export function MaxFlowCalibrationDialog() {
  const [start, setStart] = useState("5");
  const [end, setEnd] = useState("20");
  const [step, setStep] = useState("0.5");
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
    <CalibrationDialog
      id="max-flow-calibration-title"
      title="Max volumetric speed test"
      wiki={WIKI}
      message={message}
      onMessageClose={() => setMessage(null)}
      onOk={onStart}
    >
      <fieldset className="calibration-group">
        <legend>Settings</legend>
        <CalibrationNumber
          id="max-flow-start"
          label="Start volumetric speed: "
          unit="mm³/s"
          value={start}
          onChange={setStart}
        />
        <CalibrationNumber
          id="max-flow-end"
          label="End volumetric speed: "
          unit="mm³/s"
          value={end}
          onChange={setEnd}
        />
        <CalibrationNumber id="max-flow-step" label="Step: " unit="mm³/s" value={step} onChange={setStep} />
      </fieldset>
    </CalibrationDialog>
  );
}
