import type { ViewPreset } from "../viewport/camera";
import type { GizmoMode } from "../viewport/gizmos";

/** Callbacks from the mounted Shell and the shown viewport used by shortcut actions. */
export interface ShortcutHost {
  openPreferences: () => void;
  openShortcuts: () => void;
  openProjectDialog: () => void;
  openImportDialog: () => void;
  navigate: (path: "/prepare" | "/preview") => void;
  zoomBy: (delta: number) => void;
  setView: (preset: ViewPreset) => void;
  toggleGizmo: (mode: GizmoMode) => void;
  canGizmo: (mode: GizmoMode) => boolean;
  currentGizmo: () => GizmoMode | null;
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
