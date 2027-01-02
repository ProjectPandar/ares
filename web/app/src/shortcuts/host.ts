import type { ViewPreset } from "../viewport/camera";
import type { GizmoMode } from "../viewport/gizmos";
import type { ShortcutContext } from "./registry";

/** Callbacks from the mounted Shell and the shown viewport used by shortcut actions. */
export type SliderKey = "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" | "Home" | "End";

export interface ShortcutHost {
  openPreferences: () => void;
  openShortcuts: (page?: ShortcutContext) => void;
  openSpeedDial: () => void;
  openAbout: () => void;
  openProjectDialog: () => void;
  openImportDialog: () => void;
  navigate: (path: "/prepare" | "/preview" | "/devices") => void;
  zoomBy: (delta: number) => void;
  setView: (preset: ViewPreset) => void;
  fitBed: () => void;
  toggleGizmo: (mode: GizmoMode) => void;
  canGizmo: (mode: GizmoMode) => boolean;
  currentGizmo: () => GizmoMode | null;
  viewPlate: () => void;
  sendToPrinter: () => void;
  cameraAxes: () => { right: [number, number, number]; up: [number, number, number] };
  moveSlider: (key: SliderKey, increment: number) => void;
  openGoToLayer: () => void;
  isPrepare: () => boolean;
  cycleTab: (step: 1 | -1) => void;
  toggleSidebar: () => void;
}

const host: Partial<ShortcutHost> = {};

export function registerShortcutHost(patch: Partial<ShortcutHost>): () => void {
  Object.assign(host, patch);
  return () => {
    for (const key of Object.keys(patch) as (keyof ShortcutHost)[]) {
      if (host[key] === patch[key]) delete host[key];
    }
  };
}

export const shortcutHost = () => host;
