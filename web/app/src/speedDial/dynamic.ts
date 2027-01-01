import type { TabOption } from "./rules";

/** Ares notebook pages shown by the tab phase: only the two routes the app has. */
export const aresTabs = (): TabOption[] => [
  { id: "prepare", title: "Prepare", icon: "tab_3d_active" },
  { id: "preview", title: "Preview", icon: "tab_preview_active" },
];
