import type { CoordinateType } from "./types.js";

type AlignType = "front" | "back" | "left" | "right" | "centerX" | "centerY" | "bottom" | "centerZ" | "top";
type DistributeType = "x" | "y" | "z";

/** Align and distribute edits: object lists stay world; copies and parts carry coordinates. */
export type PlaterAlignEdit =
  | { op: "align"; alignType: AlignType; parent: "selection" | "plate"; objects: readonly number[] }
  | {
      op: "align";
      alignType: AlignType;
      parent: "selection" | "plate";
      instances: readonly (readonly [number, number])[];
      coordinates: CoordinateType;
    }
  | { op: "distribute"; distributeType: DistributeType; objects: readonly number[] }
  | {
      op: "distribute";
      distributeType: DistributeType;
      instances: readonly (readonly [number, number])[];
      coordinates: CoordinateType;
    }
  | {
      op: "alignParts";
      object: number;
      instance: number;
      volumes: readonly number[];
      mode: "instance" | "volume";
      alignType: AlignType;
      parent: "selection" | "plate";
      coordinates: CoordinateType;
    }
  | {
      op: "distributeParts";
      object: number;
      instance: number;
      volumes: readonly number[];
      mode: "instance" | "volume";
      distributeType: DistributeType;
      coordinates: CoordinateType;
    };
