import type { RecentProject } from "../state/recentFiles";
import { selectPlate } from "../state/plates";
import { openRecentProject } from "../state/projectClose";
import { useApp } from "../state/store";
import type { SpeedDialAction } from "./actions";
import type { TabOption } from "./rules";

/** Ares notebook pages shown by the tab phase: only the two routes the app has. */
export const aresTabs = (): TabOption[] => [
  { id: "prepare", title: "Prepare", icon: "tab_3d_active" },
  { id: "preview", title: "Preview", icon: "tab_preview_active" },
];

/** One Gate/Plate action per plate of the open project (`ActionRegistry.cpp:849-894`). */
export function plateActions(): SpeedDialAction[] {
  const state = useApp.getState();
  if (!state.plater || !state.scene) return [];
  return state.scene.plates.map((plate, index) => ({
    id: `orca_plate_goto:${index}:orca`,
    title: `Go to Plate ${index + 1}${plate.name ? ` (${plate.name})` : ""}`,
    group: "Plate",
    icon: "",
    source: "OrcaSlicer",
    run: () => {
      void selectPlate(index);
    },
  }));
}

/** One action per recent project copy, newest first from the store (`ActionRegistry.cpp:896-934`). */
export function recentProjectActions(
  entries: readonly RecentProject[] = useApp.getState().recentFiles,
): SpeedDialAction[] {
  return entries.map((entry) => ({
    id: `orca_recent_project:${entry.filename}:orca`,
    title: entry.filename,
    group: "Recent Projects",
    icon: "",
    source: entry.filename,
    run: () => {
      void openRecentProject(entry);
    },
  }));
}
