import type { SliceResult } from "@ares-slicer/wasm";
import { projectStem } from "./fileNames";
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
  const { slice } = useApp.getState();
  if (slice.status === "done") download(slice.gcode, gcodeFileName());
}

/** Saves every sliced plate's G-code, one file per plate. */
export function exportAllGcode() {
  for (const [index, { gcode }] of Object.entries(useApp.getState().plateSlices))
    download(gcode, gcodeFileName(Number(index)));
}

/** Shows a slice result and resets the preview to every layer (GCodeViewer::load). */
export function setSliceResult(result: SliceResult, elapsedMs: number) {
  const top = Math.max(0, (result.toolpaths?.layerZs.length ?? 1) - 1);
  useApp.setState(({ plateErrors, currentPlate }) => ({
    plateErrors: Object.fromEntries(Object.entries(plateErrors).filter(([index]) => Number(index) !== currentPlate)),
    slice: { ...result, status: "done", elapsedMs },
    // IMSlider::SetSelectionSpan resets the saved one layer to the middle.
    preview: {
      ...DEFAULT_PREVIEW,
      layers: [0, top],
      oneLayerValue: Math.floor(top / 2),
      visibleOptions: result.toolpaths?.visibleOptions ?? 0,
      // The view type is a viewer setting a new G-code keeps.
      viewType: useApp.getState().preview.viewType,
    },
  }));
}
