import { create } from "zustand";
import { saveConfig, storedConfig } from "../state/persistence";

export type ViewMenuKey =
  | "navigator"
  | "zoomButton"
  | "overhang"
  | "outline"
  | "wireframe"
  | "xray"
  | "axes"
  | "gridlines"
  | "focusMode"
  | "labels"
  | "showImexToolheadBoxes";

export interface ViewMenuState {
  navigator: boolean;
  zoomButton: boolean;
  overhang: boolean;
  outline: boolean;
  wireframe: boolean;
  xray: boolean;
  axes: boolean;
  gridlines: boolean;
  focusMode: boolean;
  labels: boolean;
  showImexToolheadBoxes: boolean;
}

/** GUI_App/AppConfig defaults: show_3d_navigator, show_canvas_zoom_button, show_plate_gridlines, focus_mode; runtime defaults for the rest. */
const initial = (): ViewMenuState => ({
  navigator: storedConfig.show3dNavigator ?? true,
  zoomButton: storedConfig.showCanvasZoomButton ?? true,
  overhang: storedConfig.showOverhang ?? false,
  outline: storedConfig.showOutline ?? false,
  wireframe: false,
  xray: false,
  axes: storedConfig.showAxes ?? true,
  gridlines: storedConfig.showPlateGridlines ?? true,
  focusMode: storedConfig.focusMode ?? false,
  labels: storedConfig.showLabels ?? false,
  showImexToolheadBoxes: storedConfig.showImexToolheadBoxes ?? true,
});

export const useViewMenu = create<ViewMenuState>(initial);

const persisted: Partial<Record<ViewMenuKey, string>> = {
  navigator: "show3dNavigator",
  zoomButton: "showCanvasZoomButton",
  overhang: "showOverhang",
  outline: "showOutline",
  gridlines: "showPlateGridlines",
  focusMode: "focusMode",
  labels: "showLabels",
  axes: "showAxes",
  showImexToolheadBoxes: "showImexToolheadBoxes",
};

export function toggleViewMenu(key: ViewMenuKey) {
  const value = !useViewMenu.getState()[key];
  useViewMenu.setState({ [key]: value });
  const field = persisted[key];
  if (field) saveConfig({ [field]: value } as Partial<typeof storedConfig>);
}
