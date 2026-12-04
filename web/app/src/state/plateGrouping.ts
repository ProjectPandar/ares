/**
 * A plate's filament grouping dialog (Plater::open_filament_map_setting_dialog, Plater.cpp:23269-23330):
 * FilamentMapDialog on the plate's own mode and maps; OK sets them on that plate and drops its slice alone.
 */
import { extruderState } from "./extruders";
import { selectPlate } from "./plates";
import { useApp } from "./store";

export type GroupingPage = "Auto" | "Custom";

/** What the dialog opens on. */
export interface GroupingInput {
  plate: number;
  /** The plate's own `filament_map_mode`. */
  mode: string;
  /** `get_real_filament_maps`: the plate's maps, else the global `filament_map`, as stored. */
  realMaps: number[];
  /** `realMaps` sized to the filaments, filled with the left nozzle (Plater.cpp:23285-23286). */
  maps: number[];
  /** The 1-based filaments the plate uses (`get_extruders(true)`). */
  used: number[];
}

/** FilamentMapDialog's first page: Custom for a Manual or Nozzle Manual plate (FilamentMapDialog.cpp:246-252). */
export const openingPage = (mode: string): GroupingPage =>
  mode === "Manual" || mode === "Nozzle Manual" ? "Custom" : "Auto";

/** The plate's icon makes it current, then opens the dialog on its grouping. */
export async function openPlateGrouping(plate: number): Promise<GroupingInput> {
  await selectPlate(plate);
  const grouping = await useApp.getState().plater!.plateFilamentGrouping(plate);
  const { map, storedMap } = extruderState();
  const realMaps = grouping.maps ?? storedMap.map(Number);
  const maps = map.map((_, index) => realMaps[index] ?? 1);
  return { plate, mode: grouping.mode, realMaps, maps, used: grouping.used };
}

/**
 * The dialog's OK: the Auto page gives Auto For Flush, as Auto For Match needs a synced printer
 * (FilamentMapDialog.cpp:280-282); the Custom page gives Manual with its lists' maps (`on_ok`). A
 * changed mode or map invalidates the plate's slice alone (`need_invalidate`); it takes no snapshot.
 */
export async function applyPlateGrouping(input: GroupingInput, page: GroupingPage, custom: readonly number[]) {
  const mode = page === "Custom" ? "Manual" : "Auto For Flush";
  const maps = page === "Custom" ? [...custom] : input.maps;
  const { plater } = useApp.getState();
  await plater!.setPlateFilamentGrouping(input.plate, mode, page === "Custom" ? maps : undefined);
  const sameMaps =
    input.realMaps.length === maps.length && input.realMaps.every((value, index) => value === maps[index]);
  if (input.mode === mode && sameMaps) return;
  useApp.setState(({ plateSlices, slice, currentPlate }) => {
    const kept = { ...plateSlices };
    delete kept[input.plate];
    const idle = input.plate === currentPlate && slice.status !== "slicing";
    return { plateSlices: kept, ...(idle ? { slice: { status: "idle" as const } } : {}) };
  });
}
