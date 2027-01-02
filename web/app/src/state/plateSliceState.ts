import type { SliceState, SlicedPlate } from "./store";

/** One plate's picture state in the Preview plate toolbar (`GLCanvas3D.cpp:10594-10618`, `IMToolbar.hpp:18-23`). */
export type PlateSliceState =
  | { state: "empty" }
  | { state: "unsliced" }
  | { state: "slicing"; percent: number }
  | { state: "sliced" }
  | { state: "failed" };

interface SliceLike {
  gcodeCheckResult?: { errorCode?: number; filamentPrintableConflict?: readonly unknown[] };
}

export interface PlateSliceInput {
  index: number;
  plate: { instances: readonly unknown[] };
  plateSlices: Record<number, SlicedPlate>;
  plateErrors: Record<number, SliceState>;
  slice: SliceState;
  currentPlate: number;
}

const ready = (slice: SliceLike | undefined) => {
  const check = slice?.gcodeCheckResult;
  return (check?.errorCode ?? 0) === 0 && (check?.filamentPrintableConflict?.length ?? 0) === 0;
};

export function plateSliceState({
  index,
  plate,
  plateSlices,
  plateErrors,
  slice,
  currentPlate,
}: PlateSliceInput): PlateSliceState {
  if (plate.instances.length === 0) return { state: "empty" };
  if (plateErrors[index]) return { state: "failed" };
  const done = plateSlices[index];
  if (done) return ready(done) ? { state: "sliced" } : { state: "failed" };
  if (slice.status === "slicing" && currentPlate === index) {
    return { state: "slicing", percent: slice.progress?.percent ?? 0 };
  }
  return { state: "unsliced" };
}
