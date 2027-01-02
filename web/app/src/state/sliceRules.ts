import { sliceReadyForPrint } from "./sliceCheck";
import type { SliceState, SlicedPlate } from "./store";

/** MainFrame::get_enable_slice_status / get_enable_print_status (`MainFrame.cpp:2528-2660`). */
export interface SliceRulesInput {
  slicing: boolean;
  engineReady: boolean;
  printerSelectionPending: boolean;
  blocker: boolean;
  plates: readonly { instances: readonly (readonly [number, number, number])[] }[];
  objects: readonly {
    id: number;
    instances: readonly { id: readonly [number, number, number]; printable: boolean }[];
  }[];
  currentPlate: number;
  plateSlices: Record<number, SlicedPlate>;
  slice: SliceState;
  currentValidationError: boolean;
}

const readyForPrint = (slice: SlicedPlate | undefined) =>
  slice !== undefined && sliceReadyForPrint(slice.gcodeCheckResult);

const printableInstances = (
  plate: { instances: readonly (readonly [number, number, number])[] },
  objects: SliceRulesInput["objects"],
) =>
  plate.instances.filter(([objectId, instanceId]) =>
    objects.some(
      (object) =>
        object.id === objectId &&
        object.instances.some(
          (instance) => instance.id[0] === objectId && instance.id[1] === instanceId && instance.printable,
        ),
    ),
  ).length;

const plateHasInstances = (plates: SliceRulesInput["plates"], index: number) =>
  (plates[index]?.instances.length ?? 0) > 0;

export function sliceRules(input: SliceRulesInput) {
  const { slicing, engineReady, printerSelectionPending, blocker, plates, objects, currentPlate, plateSlices } = input;
  const base = !slicing && engineReady && !printerSelectionPending && !blocker;
  const current = plateSlices[currentPlate];
  const currentValid = current !== undefined;
  const currentReady = readyForPrint(current);
  const counted = plates.flatMap((plate, index) => (printableInstances(plate, objects) > 0 ? [index] : []));
  const allReady = counted.length > 0 && counted.every((index) => readyForPrint(plateSlices[index]));
  return {
    sliceAll: base,
    slicePlate: base && plateHasInstances(plates, currentPlate) && !currentValid && !input.currentValidationError,
    exportGcode: !slicing && currentValid,
    printPlate: !slicing && currentReady,
    exportAll: !slicing && allReady,
  };
}
