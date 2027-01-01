import { firstString, stringList } from "../sidebar/options";
import { setOverride } from "./overrideEdits";
import { storedConfig } from "./persistence";
import { printerBaseName } from "./presets";
import { invalidatedSlices, useApp } from "./store";

/**
 * TabPrinter::on_preset_loaded (Tab.cpp:6509-6521): a printer family change replaces
 * nozzle_volume_type with the app config's stored types for the new base printer, else with
 * the printer's default_nozzle_volume_type.
 */
export async function resetProjectNozzleTypes(
  previousBase: string,
  scene: NonNullable<ReturnType<typeof useApp.getState>["scene"]>,
) {
  if (!scene.settings || !previousBase) return;
  const values = { ...scene.settings.project, ...scene.settings.printer };
  const projectPrinter = firstString(values, "printer_settings_id") ?? "";
  if (!projectPrinter) return;
  const projectBase = await printerBaseName(projectPrinter);
  if (previousBase === projectBase) return;
  const stored = storedConfig.nozzleVolumeTypes[projectBase];
  const types = stored?.length ? stored : stringList(values, "default_nozzle_volume_type");
  const current = stringList(scene.settings.project, "nozzle_volume_type");
  if (!types.length || JSON.stringify(types) === JSON.stringify(current)) return;
  const selection = useApp.getState().presetSelection;
  if (selection?.nozzleVolumeTypes !== undefined) {
    useApp.setState(({ presetSelection, slice }) =>
      presetSelection
        ? { presetSelection: { ...presetSelection, nozzleVolumeTypes: types }, ...invalidatedSlices(slice) }
        : {},
    );
    return;
  }
  setOverride("nozzle_volume_type", types, current);
}
