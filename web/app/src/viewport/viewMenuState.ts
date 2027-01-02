import { create } from "zustand";
import { saveConfig, storedConfig } from "../state/persistence";

export type ViewMenuKey =
  | "navigator"
  | "zoomButton"
  | "overhang"
  | "outline"
  | "wireframe"
  | "xray"
  | "realisticView"
  | "perspective"
  | "autoPerspective"
  | "axes"
  | "gridlines"
  | "focusMode"
  | "labels";

export interface ViewMenuState {
  navigator: boolean;
  zoomButton: boolean;
  overhang: boolean;
  outline: boolean;
  wireframe: boolean;
  xray: boolean;
  realisticView: boolean;
  perspective: boolean;
  autoPerspective: boolean;
  axes: boolean;
  gridlines: boolean;
  focusMode: boolean;
  labels: boolean;
}

/** GUI_App/AppConfig defaults: show_3d_navigator, show_canvas_zoom_button, show_plate_gridlines, focus_mode; runtime defaults for the rest. */
const initial = (): ViewMenuState => ({
  navigator: storedConfig.show3dNavigator ?? true,
  zoomButton: storedConfig.showCanvasZoomButton ?? true,
  overhang: storedConfig.showOverhang ?? false,
  outline: storedConfig.showOutline ?? false,
  wireframe: false,
  xray: false,
  realisticView: storedConfig.realisticView ?? false,
  perspective: storedConfig.usePerspectiveCamera ?? true,
  autoPerspective: storedConfig.autoPerspective ?? false,
  axes: storedConfig.showAxes ?? true,
  gridlines: storedConfig.showPlateGridlines ?? true,
  focusMode: storedConfig.focusMode ?? false,
  labels: storedConfig.showLabels ?? false,
});

export const useViewMenu = create<ViewMenuState>(initial);

const persisted: Partial<Record<ViewMenuKey, string>> = {
  navigator: "show3dNavigator",
  zoomButton: "showCanvasZoomButton",
  overhang: "showOverhang",
  outline: "showOutline",
  realisticView: "realisticView",
  perspective: "usePerspectiveCamera",
  autoPerspective: "autoPerspective",
  gridlines: "showPlateGridlines",
  focusMode: "focusMode",
  labels: "showLabels",
  axes: "showAxes",
};

export function toggleViewMenu(key: ViewMenuKey) {
  const value = !useViewMenu.getState()[key];
  useViewMenu.setState({ [key]: value });
  const field = persisted[key];
  if (field) saveConfig({ [field]: value } as Partial<typeof storedConfig>);
}

/** Main window View menu radio rows: `use_perspective_camera` (`MainFrame.cpp:3447-3465`). */
export function setProjectionView(perspective: boolean) {
  if (useViewMenu.getState().perspective === perspective) return;
  useViewMenu.setState({ perspective });
  saveConfig({ usePerspectiveCamera: perspective });
}
