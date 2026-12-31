import { moveThumb, switchOneLayer } from "../preview/layerRange";
import { configNameForViewType } from "../preview/viewTypes";
import { saveConfig } from "./persistence";
import { setPreference } from "./preferenceActions";
import { type PreviewView, type Thumb, useApp } from "./store";

function lastLayer() {
  const { slice } = useApp.getState();
  return slice.status === "done" && slice.toolpaths ? slice.toolpaths.layerZs.length - 1 : 0;
}

/** Moves a layer slider thumb and makes it the active one. */
export function moveLayerThumb(thumb: Thumb, layer: number) {
  useApp.setState(({ preview }) => ({
    preview: { ...moveThumb(preview, thumb, layer, lastLayer()), selection: thumb },
  }));
}

/**
 * Moves the active thumb by `delta` layers: canvas arrows (GLCanvas3D::on_key)
 * and the wheel (IMSlider::on_mouse_wheel, which also saves the one layer).
 */
export function stepLayers(delta: number, wheel: boolean) {
  useApp.setState(({ preview }) => {
    const thumb = preview.oneLayer ? 1 : preview.selection;
    const next = moveThumb(preview, thumb, preview.layers[thumb] + delta, lastLayer());
    return { preview: wheel && preview.oneLayer ? { ...next, oneLayerValue: next.layers[1] } : next };
  });
}

/** Moves the upper layer thumb by `delta` (GLCanvas3D::on_key Left/Right past the moves slider ends). */
export function stepTopLayer(delta: number) {
  useApp.setState(({ preview }) => ({ preview: moveThumb(preview, 1, preview.layers[1] + delta, lastLayer()) }));
}

export function toggleOneLayer() {
  useApp.setState(({ preview }) => ({ preview: switchOneLayer(preview, lastLayer()) }));
}

/** GUI_App::show_gcode_window, persisted like `show_gcode_window`. */
export function setGcodeWindow(gcodeWindow: boolean) {
  saveConfig({ gcodeWindow });
  useApp.setState({ gcodeWindow });
}

/** GUI_App::toggle_show_gcode_window, persisted like `show_gcode_window`. */
export function toggleGcodeWindow() {
  setGcodeWindow(!useApp.getState().gcodeWindow);
}

export function setPreview(patch: Partial<PreviewView>) {
  if (patch.viewType !== undefined) {
    const name = configNameForViewType(patch.viewType);
    if (name) setPreference({ previewLastViewType: name });
  }
  // GCodeViewer.hpp:495-505: choosing Line Type in the box makes every role visible again.
  const next = patch.viewType === "FeatureType" ? { ...patch, hiddenRoles: 0 } : patch;
  useApp.setState(({ preview }) => ({ preview: { ...preview, ...next } }));
}
