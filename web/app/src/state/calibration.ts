import type { ProfileSelection } from "@ares-slicer/wasm";
import { loadArrangeSettings } from "./arrange";
import { extruderOverrides } from "./extruders";
import { beginSessionImport, invalidValuesWarning } from "./importSession";
import { overrideTokens } from "./presetSlice";
import { installVendors, presetCatalog, sessionRestored, updateCompatible, filamentPicksCommitted } from "./presets";
import { slicer } from "./slicer";
import { decodeSettings } from "./typedSettings";
import { invalidatedSlices, useApp } from "./store";
import type { PlaterSession } from "@ares-slicer/wasm";

export interface TemperatureCalibrationParams {
  start: number;
  end: number;
  resize: boolean;
  testModel: number;
}

/** `Temp_Calibration_Dlg::on_start` → `Plater::calib_temp`; the model is fetched only when accepted. */
export async function startTemperatureCalibration(params: TemperatureCalibrationParams) {
  const initial = useApp.getState();
  const selection = initial.presetSelection;
  if (!selection || !selection.process || selection.filaments.length === 0) {
    useApp.setState({ loadError: "Select a printer, process, and filament before calibrating." });
    return;
  }
  const process = selection.process;
  const isCurrent = beginSessionImport();
  useApp.setState({ loadingFile: true, loadError: undefined, saveError: undefined, loadWarning: undefined });
  let plater: PlaterSession | null = null;
  try {
    await sessionRestored;
    await filamentPicksCommitted();
    if (!isCurrent()) return;
    const start = Math.round(params.start);
    const end = Math.round(params.end);
    const filename = params.testModel >= 1 ? `belt_temp_tower_${start}_${end}.stl` : "temperature_tower.drc";
    const url = new URL(`calib/temperature_tower/${filename}`, document.baseURI);
    const response = await fetch(url);
    if (!response.ok) {
      throw new Error(
        params.testModel >= 1
          ? `No belt temperature tower is available for the range ${start} to ${end}℃. Use a range the tower models cover, for example 230 to 190.`
          : `Could not load calibration model ${filename}`,
      );
    }
    const model = new Uint8Array(await response.arrayBuffer());
    if (!isCurrent()) return;
    const catalog = await presetCatalog();
    const profiles: ProfileSelection = {
      machine: selection.printer,
      process,
      filaments: selection.filaments,
    };
    const project = {
      ...(selection.bedType === undefined ? {} : { curr_bed_type: selection.bedType }),
      ...selection.filamentProject,
      ...extruderOverrides(selection, selection.filaments.length),
    };
    const overrides = await overrideTokens({ ...initial.processDraft, ...project });
    plater = await slicer.createTemperatureCalibrationSession(
      model,
      filename,
      catalog,
      profiles,
      { seed: 0, placement: "none", overrides },
      start,
      end,
      params.resize,
      params.testModel,
    );
    if (!isCurrent()) {
      void plater.free();
      plater = null;
      return;
    }
    await installVendors(plater);
    const scene = await plater.scene();
    const invalid = await plater.invalidValues();
    const defs = useApp.getState().configDefs;
    const typedSettings = scene.settings && defs ? await decodeSettings(defs, scene.settings) : null;
    const previous = useApp.getState().plater;
    const session = plater;
    plater = null;
    useApp.setState(({ slice }) => ({
      presetSelection: { ...selection, filamentProject: undefined },
      file: { kind: "single", name: "Nozzle temperature test", bytes: model },
      scene,
      plater: session,
      currentPlate: 0,
      arrange: null,
      arrangeError: undefined,
      orienting: false,
      orientError: undefined,
      processDraft: {},
      typedSettings,
      loadWarning: invalidValuesWarning(invalid),
      selectedObject: null,
      selectedInstance: null,
      filamentSelection: [],
      optionJump: null,
      overrides: {},
      importMessage: undefined,
      ...invalidatedSlices(slice),
    }));
    void previous?.free();
    await loadArrangeSettings(session);
    if (!isCurrent()) return;
    await updateCompatible();
  } catch (error) {
    if (isCurrent()) useApp.setState({ loadError: (error as Error).message });
  } finally {
    void plater?.free();
    if (isCurrent()) useApp.setState({ loadingFile: false });
  }
}

export interface PressureAdvanceCalibrationParams {
  start: number;
  end: number;
  step: number;
}

/** `PA_Calibration_Dlg::on_start` → `Plater::calib_pa` PA Tower path. */
export async function startPressureAdvanceCalibration(params: PressureAdvanceCalibrationParams) {
  const initial = useApp.getState();
  const selection = initial.presetSelection;
  if (!selection || !selection.process || selection.filaments.length === 0) {
    useApp.setState({ loadError: "Select a printer, process, and filament before calibrating." });
    return;
  }
  const process = selection.process;
  const isCurrent = beginSessionImport();
  useApp.setState({ loadingFile: true, loadError: undefined, saveError: undefined, loadWarning: undefined });
  let plater: PlaterSession | null = null;
  try {
    await sessionRestored;
    await filamentPicksCommitted();
    if (!isCurrent()) return;
    const filename = "tower_with_seam.drc";
    const response = await fetch(new URL(`calib/pressure_advance/${filename}`, document.baseURI));
    if (!response.ok) throw new Error(`Could not load calibration model ${filename}`);
    const model = new Uint8Array(await response.arrayBuffer());
    if (!isCurrent()) return;
    const catalog = await presetCatalog();
    const profiles: ProfileSelection = {
      machine: selection.printer,
      process,
      filaments: selection.filaments,
    };
    const project = {
      ...(selection.bedType === undefined ? {} : { curr_bed_type: selection.bedType }),
      ...selection.filamentProject,
      ...extruderOverrides(selection, selection.filaments.length),
    };
    const overrides = await overrideTokens({ ...initial.processDraft, ...project });
    plater = await slicer.createPressureAdvanceCalibrationSession(
      model,
      filename,
      catalog,
      profiles,
      { seed: 0, placement: "none", overrides },
      params.start,
      params.end,
      params.step,
    );
    if (!isCurrent()) {
      void plater.free();
      plater = null;
      return;
    }
    await installVendors(plater);
    const scene = await plater.scene();
    const invalid = await plater.invalidValues();
    const defs = useApp.getState().configDefs;
    const typedSettings = scene.settings && defs ? await decodeSettings(defs, scene.settings) : null;
    const previous = useApp.getState().plater;
    const session = plater;
    plater = null;
    useApp.setState(({ slice }) => ({
      presetSelection: { ...selection, filamentProject: undefined },
      file: { kind: "single", name: "Pressure Advance Test", bytes: model },
      scene,
      plater: session,
      currentPlate: 0,
      arrange: null,
      arrangeError: undefined,
      orienting: false,
      orientError: undefined,
      processDraft: {},
      typedSettings,
      loadWarning: invalidValuesWarning(invalid),
      selectedObject: null,
      selectedInstance: null,
      filamentSelection: [],
      optionJump: null,
      overrides: {},
      importMessage: undefined,
      ...invalidatedSlices(slice),
    }));
    void previous?.free();
    await loadArrangeSettings(session);
    if (!isCurrent()) return;
    await updateCompatible();
  } catch (error) {
    if (isCurrent()) useApp.setState({ loadError: (error as Error).message });
  } finally {
    void plater?.free();
    if (isCurrent()) useApp.setState({ loadingFile: false });
  }
}
