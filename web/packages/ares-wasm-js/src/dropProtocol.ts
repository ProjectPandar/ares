import type { InstanceKey } from "./types.js";

/** Whole-selection and part Drop edits (`Selection::drop`). */
export type DropEdit =
  | { op: "dropObjects"; selection: readonly InstanceKey[] }
  | { op: "dropParts"; parts: readonly [number, number, number][] };
