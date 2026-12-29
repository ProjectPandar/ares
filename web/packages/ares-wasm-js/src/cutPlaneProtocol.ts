/** Cut-plane editor frame returned by the core (`GLGizmoCut3D` state). */
export interface CutPlaneState {
  center: [number, number, number];
  rotation: [number, number, number, number, number, number, number, number, number];
  rotationDegrees: [number, number, number];
  initialCenter: [number, number, number];
  boundsMin: [number, number, number];
  boundsMax: [number, number, number];
  radius: number;
  planeRadius: number;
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
    | { op: "close" };
  globalOverrides?: Record<string, string | string[]>;
}

export type CutPlaneResponse = { state: CutPlaneState | null };
