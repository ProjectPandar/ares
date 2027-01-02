import { SliceFailureError, type SliceResult } from "@ares-slicer/wasm";
import { setSliceResult } from "./gcodeExport";
import { liveValidationFromSlice } from "./liveValidation";
import { type SlicedPlate, type SliceErrorState, useApp } from "./store";

function sliceErrorState(error: Error): SliceErrorState {
  const failure = error instanceof SliceFailureError ? error : undefined;
  return {
    status: "error",
    error: error.message,
    warnings: failure?.warnings ?? [],
    ...(failure?.target === undefined ? {} : { target: failure.target }),
    ...(failure?.validation ? { validation: true } : {}),
  };
}

/**
 * Records one plate's slice answer or failure. Both the sequential path and the
 * helper pool go through here; `show` also makes the answer the displayed
 * `slice` result and preview (the last plate at the end of Slice all).
 */
export function applySliceOutcome(index: number, outcome: SliceResult | Error, elapsedMs: number, show: boolean) {
  if (outcome instanceof Error) {
    const failed = sliceErrorState(outcome);
    const failure = outcome instanceof SliceFailureError ? outcome : undefined;
    useApp.setState(({ plateErrors }) => {
      const next = liveValidationFromSlice({
        plate: index,
        warnings: failure?.warnings ?? [],
        ...(failure === undefined ? {} : { failure }),
      });
      return {
        ...(show ? { slice: failed } : {}),
        plateErrors: { ...plateErrors, [index]: failed },
        ...(next === undefined ? {} : { liveValidation: next }),
      };
    });
    return;
  }
  const done: SlicedPlate = { ...outcome, status: "done", elapsedMs };
  if (show) {
    setSliceResult(outcome, elapsedMs);
    useApp.setState(({ plateSlices }) => ({
      plateSlices: { ...plateSlices, [index]: done },
      liveValidation: liveValidationFromSlice({ plate: index, warnings: outcome.warnings }),
    }));
    return;
  }
  useApp.setState(({ plateSlices, plateErrors }) => ({
    plateSlices: { ...plateSlices, [index]: done },
    plateErrors: Object.fromEntries(Object.entries(plateErrors).filter(([key]) => Number(key) !== index)),
    liveValidation: liveValidationFromSlice({ plate: index, warnings: outcome.warnings }),
  }));
}
