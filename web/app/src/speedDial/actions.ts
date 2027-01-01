import { SPEED_DIAL_CATALOG, type SpeedDialCommandId } from "./catalog";
import type { SearchableAction } from "./rules";
import { runs } from "./runs";

export interface SpeedDialAction extends SearchableAction {
  id: SpeedDialCommandId;
  title: string;
  group: string;
  icon: string;
  source: string;
  run: (param?: string) => void | Promise<void>;
}

export function speedDialPool(): SpeedDialAction[] {
  return SPEED_DIAL_CATALOG.map((entry) => ({
    ...entry,
    source: "OrcaSlicer",
    run: runs[entry.id],
  }));
}
