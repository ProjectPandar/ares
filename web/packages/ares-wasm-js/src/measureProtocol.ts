/** Measure tool worker requests and plater edit op. */
export type MeasureEdit =
  | { op: "measureScale"; ratio: number }
  | { op: "assembleAction"; action: string; value: number }
  | { op: "assembleSetXyz"; axis: number; value: number };

export type MeasureWorkerRequest =
  | {
      id: number;
      kind: "platerMeasureOpen";
      sessionId: number;
      selected: number[];
      useInches: boolean;
      selectionMode: "instance" | "volume";
      frame?: "prepare" | "assemble";
    }
  | { id: number; kind: "platerMeasureClose" | "platerMeasureState"; sessionId: number }
  | {
      id: number;
      kind: "platerMeasureSetSelection";
      sessionId: number;
      selected: number[];
      selectionMode: "instance" | "volume";
    }
  | { id: number; kind: "platerMeasurePickCenter"; sessionId: number; slot: number }
  | { id: number; kind: "platerMeasureSetInches"; sessionId: number; useInches: boolean }
  | {
      id: number;
      kind: "platerMeasurePick" | "platerMeasureHover";
      sessionId: number;
      target: [number, number, number];
      face: number;
      point: [number, number, number];
      pointSelection?: boolean;
    }
  | { id: number; kind: "platerMeasureReset"; sessionId: number; which: number }
  | {
      id: number;
      kind: "platerAssembleOpen" | "platerAssembleSetSelection";
      sessionId: number;
      selected: number[];
      useInches?: boolean;
      selectionMode: "instance" | "volume";
      frame?: "prepare" | "assemble";
    }
  | { id: number; kind: "platerAssembleSetMode"; sessionId: number; mode: "face" | "point" }
  | { id: number; kind: "platerAssembleAction"; sessionId: number; action: string; value: number }
  | { id: number; kind: "platerAssembleSetXyz"; sessionId: number; axis: number; value: number }
  | { id: number; kind: "platerMeasureEscape"; sessionId: number };
