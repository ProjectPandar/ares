import type { SliceState, SlicedPlate } from "./store";

/** MainFrame::get_enable_slice_status / get_enable_print_status (`MainFrame.cpp:2528-2660`). */
export interface SliceRulesInput {
  slicing: boolean;
  engineReady: boolean;
  printerSelectionPending: boolean;
  blocker: boolean;
  plates: readonly { instances: readonly unknown[] }[];
  currentPlate: number;
  plateSlices: Record<number, SlicedPlate>;
  slice: SliceState;
  currentValidationError: boolean;
}

const readyForPrint = (slice: SlicedPlate | undefined) => {
  const check = slice?.gcodeCheckResult;
  return !!slice && (check?.errorCode ?? 0) === 0 && (check?.filamentPrintableConflict?.length ?? 0) === 0;
};

export function sliceRules(input: SliceRulesInput) {
  const { slicing, engineReady, printerSelectionPending, blocker, plates, currentPlate, plateSlices } = input;
  const base = !slicing && engineReady && !printerSelectionPending && !blocker;
  const current = plateSlices[currentPlate];
  const currentValid = current !== undefined;
  const currentReady = readyForPrint(current);
  const nonempty = plates.flatMap((plate, index) => (plate.instances.length > 0 ? [index] : []));
  const allReady = nonempty.length > 0 && nonempty.every((index) => readyForPrint(plateSlices[index]));
  return {
    sliceAll: base,
    slicePlate: base && !currentValid && !input.currentValidationError,
    exportGcode: !slicing && currentValid,
    printPlate: !slicing && currentReady,
    exportAll: !slicing && allReady,
  };
}
