import type { SliceResult } from "@ares-slicer/wasm";
import { defaultPreviewView } from "../preview/viewTypes";
import { projectStem } from "./fileNames";
import { currentPreferences } from "./preferenceActions";
import { previewOnly } from "./previewOnly";
import { DEFAULT_PREVIEW, useApp } from "./store";

/** `<project>_plate_<n>.gcode` of plate `index`, the current plate by default. */
export function gcodeFileName(index = useApp.getState().currentPlate): string {
  const { file, scene } = useApp.getState();
  const stem = projectStem(file?.name, "plate");
  return `${stem}_plate_${scene?.plates[index]?.id ?? 1}.gcode`;
}

export function downloadBlob(blob: Blob, name: string) {
  const url = URL.createObjectURL(blob);
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  URL.revokeObjectURL(url);
}

export function download(bytes: Uint8Array<ArrayBuffer>, name: string, type = "text/x-gcode") {
  downloadBlob(new Blob([bytes], { type }), name);
}

export function exportGcode() {
  const state = useApp.getState();
  if (previewOnly(state)) return;
  if (state.slice.status === "done") download(state.slice.gcode, gcodeFileName());
}

/** Saves every sliced plate's G-code, one file per plate. */
export function exportAllGcode() {
  const state = useApp.getState();
  if (previewOnly(state)) return;
  for (const [index, { gcode }] of Object.entries(state.plateSlices)) download(gcode, gcodeFileName(Number(index)));
}

let appliedDefaultViewTypeKey = "";
let previewVisibilityInitialized = false;

/** Shows a slice result and resets the preview to every layer (GCodeViewer::load). */
export function setSliceResult(result: SliceResult, elapsedMs: number) {
  const top = Math.max(0, (result.toolpaths?.layerZs.length ?? 1) - 1);
  const preferences = currentPreferences();
  const multiMaterial = (result.toolpaths?.filamentLegend.rows.length ?? 0) > 1;
  const applied = defaultPreviewView(
    preferences.previewDefaultViewType,
    preferences.previewLastViewType,
    multiMaterial,
  );
  const previous = useApp.getState().preview;
  const viewType = applied.key === appliedDefaultViewTypeKey ? previous.viewType : applied.viewType;
  appliedDefaultViewTypeKey = applied.key;
  const visibility = previewVisibilityInitialized
    ? { hiddenRoles: previous.hiddenRoles, visibleOptions: previous.visibleOptions }
    : { hiddenRoles: DEFAULT_PREVIEW.hiddenRoles, visibleOptions: result.toolpaths?.visibleOptions ?? 0 };
  if (result.toolpaths) previewVisibilityInitialized = true;
  useApp.setState(({ plateErrors, currentPlate }) => ({
    plateErrors: Object.fromEntries(Object.entries(plateErrors).filter(([index]) => Number(index) !== currentPlate)),
    slice: { ...result, status: "done", elapsedMs },
    // IMSlider::SetSelectionSpan resets the saved one layer to the middle.
    preview: {
      ...DEFAULT_PREVIEW,
      layers: [0, top],
      oneLayerValue: Math.floor(top / 2),
      hiddenRoles: visibility.hiddenRoles,
      visibleOptions: visibility.visibleOptions,
      // The default applies only when its key changes (GCodeViewer.cpp:1303-1307); a hand pick survives a reslice.
      viewType,
    },
  }));
}
