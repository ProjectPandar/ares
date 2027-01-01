export interface TemperatureCalibrationRequest {
  id: number;
  kind: "platerCreateTemperatureCalibration";
  sessionId: number;
  input: Uint8Array;
  filename: string;
  catalog: string | number;
  selection: string;
  options: string;
  start: number;
  end: number;
  resize: boolean;
  testModel: number;
}

export interface PressureAdvanceCalibrationRequest {
  id: number;
  kind: "platerCreatePressureAdvanceCalibration";
  sessionId: number;
  input: Uint8Array;
  filename: string;
  catalog: string | number;
  selection: string;
  options: string;
  start: number;
  end: number;
  step: number;
  mode: "tower" | "line" | "pattern";
  printNumbers: boolean;
  accelerations: number[];
  speeds: number[];
}

export interface FlowRateCalibrationRequest {
  id: number;
  kind: "platerCreateFlowRateCalibration";
  sessionId: number;
  input: Uint8Array;
  filename: string;
  catalog: string | number;
  selection: string;
  options: string;
  linear: boolean;
  pass: number;
  pattern: "archimedean" | "monotonic";
}

export interface RetractionCalibrationRequest {
  id: number;
  kind: "platerCreateRetractionCalibration";
  sessionId: number;
  input: Uint8Array;
  filename: string;
  catalog: string | number;
  selection: string;
  options: string;
  start: number;
  end: number;
  step: number;
}

export interface MaxFlowCalibrationRequest {
  id: number;
  kind: "platerCreateMaxFlowCalibration";
  sessionId: number;
  input: Uint8Array;
  filename: string;
  catalog: string | number;
  selection: string;
  options: string;
  start: number;
  end: number;
  step: number;
}

export interface VfaCalibrationRequest {
  id: number;
  kind: "platerCreateVfaCalibration";
  sessionId: number;
  input: Uint8Array;
  filename: string;
  catalog: string | number;
  selection: string;
  options: string;
  start: number;
  end: number;
  step: number;
  vfaLayerHeight: number;
  resize: boolean;
}

export type VfaAdjustment =
  | { action: "nothing" }
  | { action: "layerHeightReduced"; layerHeight: number; text: string }
  | { action: "layerHeightAndEndLowered"; layerHeight: number; end: number; text: string }
  | { action: "speedClamped"; text: string };

export interface InputShapingCalibrationParams {
  damping: boolean;
  start: number;
  end: number;
  freqStartX: number;
  freqEndX: number;
  freqStartY: number;
  freqEndY: number;
  shaperType: string;
  testModel: number;
}

export interface InputShapingCalibrationRequest extends InputShapingCalibrationParams {
  id: number;
  kind: "platerCreateInputShapingCalibration";
  sessionId: number;
  input: Uint8Array;
  filename: string;
  catalog: string | number;
  selection: string;
  options: string;
}

export interface InputShapingDialogInfo {
  shaperTypes: string[];
  firmwareNote: string;
  reprapFirmware: boolean;
  frequencyMin: number;
  frequencyMax: number;
  dampingMin: number;
  dampingMax: number;
}

export interface InputShapingValidationRequest {
  damping: boolean;
  reprap: boolean;
  freqStartX: number | null;
  freqEndX: number | null;
  freqStartY: number | null;
  freqEndY: number | null;
  start: number | null;
  end: number | null;
}

export interface CorneringCalibrationParams {
  start: number;
  end: number;
  testModel: number;
}

export interface CorneringCalibrationRequest extends CorneringCalibrationParams {
  id: number;
  kind: "platerCreateCorneringCalibration";
  sessionId: number;
  input: Uint8Array;
  filename: string;
  catalog: string | number;
  selection: string;
  options: string;
}

export interface CorneringDialogInfo {
  start: string;
  end: string;
  units: string;
  note: string;
  secondaryNote: string | null;
  maxEnd: number;
  warningThreshold: number;
  junctionDeviation: boolean;
}

export interface CorneringValidationRequest {
  flavor: string;
  maxJunctionDeviation: number;
  start: number | null;
  end: number | null;
}

export interface CorneringValidation {
  error: string | null;
  warning: string | null;
}
