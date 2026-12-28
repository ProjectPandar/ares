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
