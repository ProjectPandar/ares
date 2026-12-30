/** A `nozzle_volume_type` value (PrintConfig.cpp:724-731). */
export type NozzleVolumeType =
  "Standard" | "High Flow" | "Hybrid" | "TPU High Flow" | "E3D High Flow" | "Extra High Flow";

/** The extruder cards' nozzle count (updateNozzleCountDisplay, Plater.cpp:4045-4064). */
export type NozzleCountState = {
  /** The badge count per extruder; null hides the badge and its edit button. */
  badges: (number | null)[];
  /** Whether each extruder's flow choices include Hybrid. */
  hybrid: boolean[];
};

/** "Set nozzle count" (ManualNozzleCountDialog) as the session opens it; core validates each choice. */
export type NozzleCountDialog = {
  extruder: number;
  volumeType: NozzleVolumeType;
  /** One count choice per shown type, each offering 0 to `max`. */
  rows: { volumeType: NozzleVolumeType; count: number }[];
  max: number;
  forceNoZero: boolean;
  /** The error while it is shown; Confirm is disabled with it. */
  error: string | null;
};

export type NozzleCountOperation =
  | { op: "seed"; printer?: string; volumeTypes: string }
  | { op: "inherit"; previous: number }
  | { op: "state"; volumeTypes: string }
  | { op: "dialog"; extruder: number; volumeTypes: string }
  | { op: "set"; dialog: string; volumeTypes: string }
  | { op: "switch"; extruder: number; volumeTypes: string; recalculate: boolean };

export type NozzleCountRequest =
  | { id: number; kind: "platerNozzleCount"; sessionId: number; operation: NozzleCountOperation }
  | { id: number; kind: "printerNozzleCount"; printer: string; volumeTypes: string }
  | { id: number; kind: "chooseNozzleCount"; dialog: string; volumeType: NozzleVolumeType; count: number };
