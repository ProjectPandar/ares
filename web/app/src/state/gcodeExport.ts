import type { SliceResult } from "@ares-slicer/wasm";
import { defaultPreviewView } from "../preview/viewTypes";
import { currentPreferences } from "./preferenceActions";
import { DEFAULT_PREVIEW, useApp } from "./store";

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

function exported(name: string) {
  useApp.setState({ exportFinishedNotice: `Exported successfully\n${name}` });
}

export function exportGcode() {
  const { slice } = useApp.getState();
  if (slice.status !== "done") return;
  if (slice.filenameError) {
    useApp.setState({ exportNotices: [slice.filenameError] });
    return;
  }
  useApp.setState({ exportNotices: undefined });
  download(slice.gcode, slice.filename);
  exported(slice.filename);
}

/** Saves every sliced plate's G-code, one file per plate. */
export function exportAllGcode() {
  const slices = Object.values(useApp.getState().plateSlices);
  const errors = slices.flatMap((sliced) => (sliced.filenameError ? [sliced.filenameError] : []));
  if (errors.length > 0) {
    useApp.setState({ exportNotices: errors });
    return;
  }
  useApp.setState({ exportNotices: undefined });
  for (const sliced of slices) {
    download(sliced.gcode, sliced.filename);
    exported(sliced.filename);
  }
}

let appliedDefaultViewTypeKey = "";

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
  const viewType = applied.key === appliedDefaultViewTypeKey ? useApp.getState().preview.viewType : applied.viewType;
  appliedDefaultViewTypeKey = applied.key;
  useApp.setState(({ plateErrors, currentPlate }) => ({
    plateErrors: Object.fromEntries(Object.entries(plateErrors).filter(([index]) => Number(index) !== currentPlate)),
    slice: { ...result, status: "done", elapsedMs },
    // IMSlider::SetSelectionSpan resets the saved one layer to the middle.
    preview: {
      ...DEFAULT_PREVIEW,
      layers: [0, top],
      oneLayerValue: Math.floor(top / 2),
      visibleOptions: result.toolpaths?.visibleOptions ?? 0,
      // The default applies only when its key changes (GCodeViewer.cpp:1303-1307); a hand pick survives a reslice.
      viewType,
    },
  }));
}
