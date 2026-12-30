import { useEffect, useRef } from "react";
import { slicePlate } from "./actions";
import { liveValidationHasError } from "./liveValidation";
import { useApp } from "./store";

let timer: ReturnType<typeof setTimeout> | undefined;
let queued = false;
let afterCancel = false;
let previewShown = false;

export function setAutoReslicePreview(preview: boolean) {
  previewShown = preview;
  if (!preview) {
    clearTimer();
    queued = false;
  }
}

function printableInstanceOnPlate(state: ReturnType<typeof useApp.getState>): boolean {
  const scene = state.scene;
  const plate = scene?.plates[state.currentPlate];
  if (!scene || !plate) return false;
  return plate.instances.some(([objectId, instanceId]) =>
    scene.objects.some(
      (object) =>
        object.id === objectId &&
        object.instances.some(
          (instance) => instance.id[0] === objectId && instance.id[1] === instanceId && instance.printable,
        ),
    ),
  );
}

function clearTimer() {
  if (timer !== undefined) {
    clearTimeout(timer);
    timer = undefined;
  }
}

function canAutoSlice(): boolean {
  const state = useApp.getState();
  if (!state.preferences.autoSliceAfterChange) return false;
  if (!previewShown) return false;
  if (!state.file || !state.scene || state.scene.objects.length === 0) return false;
  return printableInstanceOnPlate(state);
}

function triggerAutoReslice() {
  if (!canAutoSlice()) return;
  const state = useApp.getState();
  if (state.slice.status === "slicing") {
    afterCancel = true;
    return;
  }
  if (state.liveValidation?.plate === state.currentPlate && liveValidationHasError(state.liveValidation.result)) return;
  void slicePlate();
}

/** `Plater::priv::schedule_auto_reslice_if_needed` (`Plater.cpp:11164-11238`). */
export function scheduleAutoReslice(preview: boolean) {
  setAutoReslicePreview(preview);
  if (!canAutoSlice()) return;
  const state = useApp.getState();
  if (state.slice.status === "slicing") {
    afterCancel = true;
    return;
  }
  const delay = Math.max(0, Math.floor(state.preferences.autoSliceChangeDelaySeconds));
  if (delay > 0) {
    clearTimer();
    timer = setTimeout(() => {
      timer = undefined;
      triggerAutoReslice();
    }, delay * 1000);
    return;
  }
  if (queued) return;
  queued = true;
  setTimeout(() => {
    queued = false;
    triggerAutoReslice();
  }, 0);
}

export function autoResliceAfterSliceStopped() {
  if (!afterCancel) return;
  afterCancel = false;
  scheduleAutoReslice(previewShown);
}

export function resetAutoReslice() {
  clearTimer();
  queued = false;
  afterCancel = false;
}

/** Watches the slicing config inputs and the preview route; mounted once in Shell. */
export function useAutoReslice(preview: boolean) {
  const presetSelection = useApp((state) => state.presetSelection);
  const processDraft = useApp((state) => state.processDraft);
  const printerDraft = useApp((state) => state.printerDraft);
  const filamentDrafts = useApp((state) => state.filamentDrafts);
  const overrides = useApp((state) => state.overrides);
  const enabled = useApp((state) => state.preferences.autoSliceAfterChange);
  const sliceStatus = useApp((state) => state.slice.status);
  const plateNames = useApp((state) => state.scene?.plates.map((plate) => plate.name ?? "").join("\u0000") ?? "");
  const previousPreview = useRef(preview);
  const previousConfig = useRef<unknown[]>([]);
  useEffect(() => {
    setAutoReslicePreview(preview);
  }, [preview]);
  useEffect(() => {
    const config = [presetSelection, processDraft, printerDraft, filamentDrafts, overrides, plateNames];
    const changed =
      previousConfig.current.length > 0 &&
      config.some((value, index) => !Object.is(value, previousConfig.current[index]));
    const previewChanged = previousPreview.current !== preview;
    previousPreview.current = preview;
    previousConfig.current = config;
    if (!preview || previewChanged || !enabled || !changed) return;
    scheduleAutoReslice(preview);
  }, [presetSelection, processDraft, printerDraft, filamentDrafts, overrides, plateNames, enabled, preview]);
  useEffect(() => {
    if (sliceStatus === "slicing") return;
    autoResliceAfterSliceStopped();
  }, [sliceStatus]);
}
