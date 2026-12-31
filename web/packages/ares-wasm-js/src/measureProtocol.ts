/** Measure tool worker requests and plater edit op. */
export type MeasureEdit = { op: "measureScale"; ratio: number };

export type MeasureWorkerRequest =
  | {
      id: number;
      kind: "platerMeasureOpen";
      sessionId: number;
      selected: number[];
      useInches: boolean;
      selectionMode: "instance" | "volume";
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
  | { id: number; kind: "platerMeasureEscape"; sessionId: number };
