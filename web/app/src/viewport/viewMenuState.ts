import { create } from "zustand";
import { saveConfig, storedConfig } from "../state/persistence";

export type ViewMenuKey = "navigator" | "zoomButton" | "axes" | "gridlines" | "focusMode" | "labels";

export interface ViewMenuState {
  navigator: boolean;
  zoomButton: boolean;
  axes: boolean;
  gridlines: boolean;
  focusMode: boolean;
}

/** GUI_App/AppConfig defaults: show_3d_navigator, show_canvas_zoom_button, show_outline, show_plate_gridlines, focus_mode; runtime defaults for the rest. */
const initial = (): ViewMenuState => ({
  navigator: storedConfig.show3dNavigator ?? true,
  zoomButton: storedConfig.showCanvasZoomButton ?? true,
  axes: storedConfig.showAxes ?? true,
  gridlines: storedConfig.showPlateGridlines ?? true,
  focusMode: storedConfig.focusMode ?? false,
});

export const useViewMenu = create<ViewMenuState>(initial);

const persisted: Partial<Record<ViewMenuKey, string>> = {
  navigator: "show3dNavigator",
  zoomButton: "showCanvasZoomButton",
  gridlines: "showPlateGridlines",
  focusMode: "focusMode",
  axes: "showAxes",
};

export function toggleViewMenu(key: ViewMenuKey) {
  const value = !useViewMenu.getState()[key];
  useViewMenu.setState({ [key]: value });
  const field = persisted[key];
  if (field) saveConfig({ [field]: value } as Partial<typeof storedConfig>);
}
