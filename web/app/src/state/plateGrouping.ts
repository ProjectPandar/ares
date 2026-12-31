/**
 * A plate's filament grouping dialog (Plater::open_filament_map_setting_dialog, Plater.cpp:23269-23330):
 * FilamentMapDialog on the plate's own mode and maps; OK sets them on that plate and drops its slice alone.
 * The sidebar's panel writes the current plate through the same setter.
 */
import { extruderState, isDual } from "./extruders";
import { selectPlate } from "./plates";
import { useApp } from "./store";

export type GroupingPage = "Auto" | "Custom";

/** What the dialog opens on, and what the sidebar's panel shows of the current plate. */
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
  /** `Plater.cpp:23273-23300`: opened from the G-code viewer, OK re-slices after a change. */
  reslice?: boolean;
}

/** FilamentMapDialog's first page: Custom for a Manual or Nozzle Manual plate (FilamentMapDialog.cpp:246-252). */
export const openingPage = (mode: string): GroupingPage =>
  mode === "Manual" || mode === "Nozzle Manual" ? "Custom" : "Auto";

/** The grouping of the plate at 0-based `plate`, as the dialog and the sidebar's panel read it. */
export async function readPlateGrouping(plate: number): Promise<GroupingInput> {
  const grouping = await useApp.getState().plater!.plateFilamentGrouping(plate);
  const { map, storedMap } = extruderState();
  const realMaps = grouping.maps ?? storedMap.map(Number);
  const maps = map.map((_, index) => realMaps[index] ?? 1);
  return { plate, mode: grouping.mode, realMaps, maps, used: grouping.used };
}

/** The plate's icon makes it current, then opens the dialog on its grouping. */
export async function openPlateGrouping(plate: number): Promise<GroupingInput> {
  await selectPlate(plate);
  return readPlateGrouping(plate);
}

/** Opens the grouping dialog over the shell (placement notice's regroup link). */
export async function openPlateGroupingDialog(plate: number, reslice = false): Promise<void> {
  if (useApp.getState().currentPlate !== plate) await selectPlate(plate);
  const input = await readPlateGrouping(plate);
  useApp.setState({ plateGroupingDialog: { ...input, reslice } });
}

/**
 * Reads the current plate's grouping for the sidebar's panel. A dual-nozzle printer whose session is the
 * project's own has a plate to target; sidebar-picked presets keep their project-level grouping, which the
 * preset slice composes, and an STL without a session has no plate at all.
 */
export async function refreshPlateGrouping() {
  const { plater, presetSelection, printerPanel, currentPlate } = useApp.getState();
  if (!plater || presetSelection || !isDual(printerPanel)) {
    if (useApp.getState().plateGrouping) useApp.setState({ plateGrouping: null });
    return;
  }
  // A session replaced while the read is in flight rejects it, and its answer is no longer the panel's.
  const grouping = await readPlateGrouping(currentPlate).catch(() => null);
  const current = useApp.getState();
  if (current.plater === plater && current.currentPlate === currentPlate) {
    useApp.setState({ plateGrouping: grouping });
  }
}

// The panel's plate follows the session: a new plater, another current plate, a sidebar selection, another
// printer, an edited scene, or a plate slice dropped by a grouping write.
useApp.subscribe((state, previous) => {
  if (
    state.plater === previous.plater &&
    state.currentPlate === previous.currentPlate &&
    state.presetSelection === previous.presetSelection &&
    state.printerPanel === previous.printerPanel &&
    state.scene === previous.scene &&
    state.plateSlices === previous.plateSlices
  ) {
    return;
  }
  void refreshPlateGrouping();
});

/**
 * Writes `mode` on the plate, with `maps` for a Manual grouping; any other mode clears that plate's maps,
 * which is what the plate's setter does on a changed real mode. The panel shows the pick at once, and the
 * read that follows confirms it. A changed mode or map invalidates the plate's slice alone
 * (`need_invalidate`); it takes no snapshot.
 */
export async function writePlateGrouping(
  input: GroupingInput,
  mode: string,
  maps: readonly number[],
): Promise<boolean> {
  const { plater, plateGrouping } = useApp.getState();
  if (!plater) return false;
  const manual = mode === "Manual";
  const realMaps = manual ? [...maps] : extruderState().storedMap.map(Number);
  if (plateGrouping?.plate === input.plate) {
    const shown = { ...input, mode, realMaps, maps: input.maps.map((_, index) => realMaps[index] ?? 1) };
    useApp.setState({ plateGrouping: shown });
  }
  await plater.setPlateFilamentGrouping(input.plate, mode, manual ? [...maps] : undefined);
  if (useApp.getState().plater !== plater) return false;
  const sameMaps =
    input.realMaps.length === maps.length && input.realMaps.every((value, index) => value === maps[index]);
  if (input.mode === mode && sameMaps) return false;
  useApp.setState(({ plateSlices, slice, currentPlate, plateGroupingRevision }) => {
    const kept = { ...plateSlices };
    delete kept[input.plate];
    const idle = input.plate === currentPlate && slice.status !== "slicing";
    return {
      plateSlices: kept,
      plateGroupingRevision: plateGroupingRevision + 1,
      ...(idle ? { slice: { status: "idle" as const } } : {}),
    };
  });
  return true;
}

/**
 * The dialog's OK: the Auto page gives Auto For Flush, as Auto For Match needs a synced printer
 * (FilamentMapDialog.cpp:280-282); the Custom page gives Manual with its lists' maps (`on_ok`).
 */
export async function applyPlateGrouping(
  input: GroupingInput,
  page: GroupingPage,
  custom: readonly number[],
): Promise<boolean> {
  const mode = page === "Custom" ? "Manual" : "Auto For Flush";
  return writePlateGrouping(input, mode, page === "Custom" ? [...custom] : input.maps);
}
