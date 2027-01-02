/** The plater printer panel: plate type and nozzle (Sidebar::update_presets printer branch). */
import { firstString } from "../sidebar/options";
import { setOverride } from "./actions";
import { saveSelection, presetCatalog, selectPrinterVariant } from "./presets";
import {
  accordBedType,
  bedTypeOptions,
  diameterString,
  type PrinterPanel,
  printerPanel,
  showsBedTypes,
} from "./printerPanel";
import { invalidatedSlices, useApp } from "./store";
import { slicer } from "./slicer";

/** The panel of the selected preset printer, or of the project's printer without a selection. */
export async function updatePrinterPanel(stillSelected = () => true) {
  const { presetSelection: selection, scene, printerDraft } = useApp.getState();
  const panelStillSelected = () => {
    const { presetSelection, scene: current } = useApp.getState();
    // An edit or a new bed replaces the scene, never the settings of the opened project.
    const sameProject = current?.settings === scene?.settings;
    return stillSelected() && presetSelection?.printer === selection?.printer && (!!selection || sameProject);
  };
  const catalog = await presetCatalog();
  // A printer whose parent is not loaded has no values (the compatible filter reports why).
  const catalogValues = selection
    ? (
        await catalog
          .presetValues("machine", [selection.printer], await slicer.configRulePrinterKeys())
          .catch(() => null)
      )?.[0]
    : undefined;
  const values = selection
    ? catalogValues && { ...catalogValues, ...printerDraft }
    : scene?.settings && { ...scene.settings.project, ...scene.settings.printer };
  if (!values) {
    if (panelStillSelected()) useApp.setState({ printerPanel: null });
    return;
  }
  const info = await catalog.printerModelInfo(firstString(values, "printer_model") ?? "");
  const defaultBedType = await slicer.resolveDefaultBedType(
    firstString(values, "default_bed_type") ?? "",
    info.model_id,
  );
  // PresetBundle::is_bbl_vendor: the model's vendor is the one installed from BBL.json.
  const bbl = info.vendor === "BBL";
  if (!panelStillSelected()) return;
  // The selected printer, or the held project's own printer without a selection.
  const { plater } = useApp.getState();
  const { show, options } = plater
    ? await plater.syncPurgeMode(selection ? values : undefined)
    : await slicer.printerPurgeMode(values);
  if (!panelStillSelected()) return;
  const panel = printerPanel(values, info, bbl, defaultBedType, { show, options });
  if (selection) {
    const own = await catalog.printerPresetVariant(selection.printer).catch(() => null);
    if (own !== null) panel.ownVariant = own;
  }
  if (!panelStillSelected()) return;
  useApp.setState({
    printerPanel: {
      ...panel,
      options: selection ? values : undefined,
    },
  });
  // Plater.cpp:3907-3912: a printer without a plate combo always takes its default
  // plate type, including when a project is opened without a preset selection.
  if (!showsBedTypes(panel)) {
    if (selection) {
      if (panel.defaultBedType && selection.bedType !== panel.defaultBedType) {
        useApp.setState((state) =>
          state.presetSelection
            ? {
                presetSelection: { ...state.presetSelection, bedType: panel.defaultBedType },
                ...invalidatedSlices(state.slice),
              }
            : {},
        );
        saveSelection();
      }
    } else {
      const stored = firstString(scene?.settings?.project, "curr_bed_type");
      if (panel.defaultBedType && stored !== panel.defaultBedType)
        setOverride("curr_bed_type", panel.defaultBedType, stored);
    }
  }
}

/**
 * Plater.cpp:3876–3908: initialize a concrete default even without a plate combo;
 * with a combo, prefer the printer's stored choice and accord it to supported choices.
 */
export function printerBedType(stored: string | undefined): string | undefined {
  const { printerPanel: panel, configDefs } = useApp.getState();
  if (!panel) return undefined;
  if (!showsBedTypes(panel)) return panel.defaultBedType;
  const def = configDefs.get("curr_bed_type")!;
  return accordBedType(bedTypeOptions(def, panel), stored ?? panel.defaultBedType);
}

/**
 * Plater::priv::on_select_bed_type (Plater.cpp:9431-9470): the plate type of the project config,
 * stored for the printer; a project without a preset selection keeps it as an edit.
 */
export function selectBedType(bedType: string) {
  const { presetSelection: selection, scene } = useApp.getState();
  if (!selection) {
    setOverride("curr_bed_type", bedType, firstString(scene?.settings?.project, "curr_bed_type"));
    return;
  }
  useApp.setState(({ slice }) => ({
    presetSelection: { ...selection, bedType },
    ...invalidatedSlices(slice),
  }));
  saveSelection();
}

/**
 * Sidebar::priv::switch_diameter_to (Plater.cpp:1908-1944): select the same model's requested
 * variant through PresetBundle::get_similar_printer_preset, retaining an already-selected variant
 * unless Bambu tool diameters differ.
 */
export async function selectDiameter(panel: PrinterPanel, diameter: string) {
  const nozzlesApart =
    panel.bbl &&
    panel.nozzleDiameters.length > 1 &&
    panel.nozzleDiameters.some((value) => diameterString(value) !== diameter);
  if (panel.ownVariant === diameter && !nozzlesApart) return;
  const { presetSelection: selection, scene } = useApp.getState();
  const current = {
    name:
      selection?.printer ??
      firstString(scene?.settings?.printer, "printer_settings_id") ??
      firstString(scene?.settings?.project, "printer_settings_id") ??
      "",
    printer_variant: panel.printerVariant,
  };
  await selectPrinterVariant(current, diameter);
}
