/**
 * The sidebar nozzle count, the edited printer's `extruder_nozzle_stats` held by the plater session
 * (Widgets/MultiNozzleSync.cpp); core owns every rule, this module only routes the app's events.
 */
import type { NozzleCountDialog, PlaterSession } from "@ares-slicer/wasm";
import { extruderState } from "./extruders";
import { queueFilamentEdit } from "./filamentQueue";
import { takeOverSlots } from "./flushingVolumes";
import { currentPreferences } from "./preferenceActions";
import { sessionConfigApplied } from "./sessionConfig";
import { slicer } from "./slicer";
import { invalidatedSlices, useApp } from "./store";

/**
 * The seed `TabPrinter::on_preset_loaded` runs on every printer load (Tab.cpp:6512-6520), once the
 * loaded printer's flow types are set. Without a session the cards show a fresh seed.
 */
export async function seedNozzleCount() {
  const { plater, printerPanel: panel } = useApp.getState();
  const { volumeTypes } = extruderState();
  const types = volumeTypes.length ? volumeTypes : (panel?.defaultNozzleVolumeTypes ?? []);
  const state = plater
    ? await plater.seedNozzleStats(types, panel?.options)
    : panel?.options && (await slicer.printerNozzleCount(panel.options, types));
  if (useApp.getState().plater === plater) useApp.setState({ nozzleCount: state ?? null });
}

/**
 * A model load without a printer load keeps the edited printer's stats; the first session of a
 * selection takes the seed its printer load made.
 */
export async function keepNozzleCount(plater: PlaterSession, previous: PlaterSession | null) {
  if (!previous) return seedNozzleCount();
  await plater.inheritNozzleStats(previous);
  const state = await plater.nozzleCountState(extruderState().volumeTypes);
  if (useApp.getState().plater === plater) useApp.setState({ nozzleCount: state });
}

/** The dialog of the 0-based `extruder`'s edit button (manuallySetNozzleCount). */
export function nozzleCountDialog(extruder: number) {
  return useApp.getState().plater?.nozzleCountDialog(extruder, extruderState().volumeTypes) ?? null;
}

/** The dialog's Confirm. */
export async function setNozzleCounts(dialog: NozzleCountDialog) {
  const { plater } = useApp.getState();
  if (!plater) return;
  const state = await plater.setNozzleCounts(dialog, extruderState().volumeTypes);
  if (useApp.getState().plater === plater)
    useApp.setState(({ slice }) => ({ nozzleCount: state, ...invalidatedSlices(slice) }));
}

/** `onNozzleVolumeTypeSwitch` after `extruder`'s flow switched (Tab.cpp:8678-8690). */
export function switchNozzleVolume(extruder: number) {
  return queueFilamentEdit(async () => {
    const { plater } = useApp.getState();
    if (!plater) return;
    // Tab.cpp:2607 gates this on auto_calculate_flush == "all".
    const recalculate = currentPreferences().autoCalculateFlush === "all";
    await sessionConfigApplied();
    const state = await plater.switchNozzleVolume(extruder, extruderState().volumeTypes, recalculate);
    if (useApp.getState().plater !== plater) return;
    useApp.setState({ nozzleCount: state });
    if (recalculate) await takeOverSlots();
  });
}
