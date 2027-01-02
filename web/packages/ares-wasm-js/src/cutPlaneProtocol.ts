/** Cut-plane editor frame returned by the core (`GLGizmoCut3D` state). */
export interface CutPlaneState {
  object: number;
  instance: number;
  instanceOffset: [number, number, number];
  center: [number, number, number];
  rotation: [number, number, number, number, number, number, number, number, number];
  rotationDegrees: [number, number, number];
  initialCenter: [number, number, number];
  boundsMin: [number, number, number];
  boundsMax: [number, number, number];
  radius: number;
  planeRadius: number;
  connectionLength: number;
  grabberRadius: number;
  snapCoarseIn: number;
  snapCoarseOut: number;
  snapFineIn: number;
  snapFineOut: number;
  parts: boolean[] | null;
  partsOneObject: boolean | null;
}

export type CutFrame = {
  center: [number, number, number];
  rotation: [number, number, number, number, number, number, number, number, number];
};

export type CutConnectorType = "plug" | "dowel" | "snap";
export type CutConnectorStyle = "prism" | "frustum";
export type CutConnectorShape = "triangle" | "square" | "hexagon" | "circle";

export interface CutConnector {
  position: [number, number, number];
  rotation: [number, number, number, number, number, number, number, number, number];
  radius: number;
  height: number;
  radiusTolerance: number;
  heightTolerance: number;
  zAngle: number;
  attributes: { type: CutConnectorType; style: CutConnectorStyle; shape: CutConnectorShape };
  spaceProportion: number;
  bulgeProportion: number;
}

export interface CutHalf {
  upper: boolean;
  modelPart: boolean;
  positions: Float32Array;
}

export interface CutGrooveMetrics {
  width: number;
  valid: boolean;
}

export interface CutConnectorValidation {
  invalid: number[];
  outsideContour: number;
  outsideObject: number;
  overlap: boolean;
  validContour: boolean;
}

export interface CutPlaneDragMove {
  axis: number;
  start: [number, number, number];
  rayOrigin: [number, number, number];
  rayDirection: [number, number, number];
  snap: boolean;
}

export interface CutPlaneDragRotate {
  axis: number;
  startRotation: [number, number, number, number, number, number, number, number, number];
  rayOrigin: [number, number, number];
  rayDirection: [number, number, number];
}

export interface CutPlaneCutLine {
  begin: [number, number, number];
  end: [number, number, number];
  rayDirection: [number, number, number];
}

export interface CutPlaneRequest {
  id: number;
  kind: "platerCutPlane";
  sessionId: number;
  operation:
    | { op: "open"; object: number; instance: number }
    | { op: "state" }
    | { op: "setCenter"; center: [number, number, number] }
    | { op: "setRotation"; degrees: [number, number, number] }
    | { op: "reset" }
    | { op: "close" }
    | { op: "flip" }
    | { op: "togglePart"; origin: [number, number, number]; direction: [number, number, number] }
    | { op: "shift"; delta: number }
    | { op: "dragMove"; request: CutPlaneDragMove }
    | { op: "dragRotate"; request: CutPlaneDragRotate }
    | { op: "cutLine"; request: CutPlaneCutLine }
    | { op: "connectorAdd"; position: [number, number, number] }
    | { op: "connectorAddWith"; position: [number, number, number]; template: CutConnector }
    | { op: "connectorsReplace"; connectors: CutConnector[] }
    | { op: "connectorMove"; index: number; position: [number, number, number] }
    | { op: "connectorRemove"; index: number }
    | { op: "connectorClear" }
    | { op: "grooveMetrics"; frame: CutFrame; groove: import("./publicExports.js").CutGroove };
  globalOverrides?: Record<string, string | string[]>;
}

export type CutPlaneResponse = {
  state: CutPlaneState | null;
  connectors: CutConnector[];
  validation: CutConnectorValidation | null;
  groove?: CutGrooveMetrics | null;
  accepted?: boolean;
};
