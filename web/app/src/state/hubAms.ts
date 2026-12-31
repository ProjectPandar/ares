import { tenantRequest } from "./cloud";
import { currentPreferences } from "./preferenceActions";
import { presetCatalog, setInstalledFilaments } from "./presetCatalog";
import { recalculatedProject } from "./flushingVolumes";
import { saveSelection } from "./presetPersistence";
import { invalidatedSlices, useApp } from "./store";

const supportKeys = ["support_filament", "support_interface_filament"] as const;

/** Sidebar::sync_ams_list's direct sync (Plater.cpp:6407–6443), with Hub printer details as input. */
export async function syncPrinterAms(id: string) {
  const { cloud, file, scene, presetSelection, processDraft, installedFilaments, compatible, slice } =
    useApp.getState();
  if (!cloud) throw new Error("Sign in to Pandar Cloud before syncing AMS trays.");
  if (slice.status === "slicing") throw new Error("Wait for slicing to finish before syncing AMS trays.");
  if (!presetSelection?.process || !presetSelection.filamentProject || compatible?.status !== "done") {
    throw new Error("Select a printer and process before syncing AMS trays.");
  }
  if (presetSelection.filamentProject.filament_is_mixed)
    throw new Error("Sync AMS is unavailable with a mixed filament.");

  const printer = await tenantRequest(`/printers/${encodeURIComponent(id)}`);
  const catalog = await presetCatalog();
  const { printer: printerName, process, filaments, filamentProject, filamentMap } = presetSelection;
  const [values] = await catalog.presetValues("process", [process], [...supportKeys]);
  const support = (key: (typeof supportKeys)[number]) => Number(processDraft[key] ?? values[key] ?? 0);
  const state = {
    ...filamentProject,
    filaments,
    filament_map: filamentMap?.map(Number) ?? filamentProject.filament_map,
    support_filament: support("support_filament"),
    support_interface_filament: support("support_interface_filament"),
  };
  const result = await catalog.syncHubAmsList(JSON.stringify(printer), {
    printer: printerName,
    process,
    installed_filaments: [...installedFilaments],
    state,
    mode: { kind: "overwrite" },
    auto_calculate_flush: currentPreferences().autoCalculateFlush,
  });
  const current = useApp.getState();
  if (
    current.cloud !== cloud ||
    current.file !== file ||
    current.scene !== scene ||
    current.presetSelection !== presetSelection ||
    current.processDraft !== processDraft ||
    current.installedFilaments !== installedFilaments ||
    current.slice.status === "slicing"
  )
    throw new Error("The session or project changed during sync. Try again.");
  if (result.sync_count === 0) return 0;

  const { filaments: synced, support_filament, support_interface_filament, ...project } = result.state;
  const updated = {
    ...presetSelection,
    filaments: synced,
    filamentProject: project,
    filamentMap: filamentMap && project.filament_map.map(String),
  };
  if (result.flush_recalculation_slots.length > 0) {
    const recalculated = await recalculatedProject(
      updated,
      result.flush_recalculation_slots.map((slot) => slot + 1),
    );
    if (recalculated) updated.filamentProject = recalculated;
  }
  const draft = { ...processDraft };
  if (support_filament !== state.support_filament) draft.support_filament = support_filament;
  if (support_interface_filament !== state.support_interface_filament) {
    draft.support_interface_filament = support_interface_filament;
  }
  const installed = [...new Set([...installedFilaments, ...result.system_filaments_to_install])];
  if (installed.length > installedFilaments.size) setInstalledFilaments(installed);
  useApp.setState({ presetSelection: updated, processDraft: draft, ...invalidatedSlices(current.slice) });
  saveSelection(updated);
  return result.sync_count;
}
