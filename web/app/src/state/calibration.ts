import type {
  ConfigOverrides,
  OptionMap,
  PlaterSession,
  PresetCatalog,
  ProfileSelection,
  ProfileSliceOptions,
} from "@ares-slicer/wasm";
import { loadArrangeSettings } from "./arrange";
import { extruderOverrides } from "./extruders";
import { beginSessionImport, invalidValuesWarning } from "./importSession";
import { overrideTokens, presetEdits } from "./presetSlice";
import { installVendors, presetCatalog, sessionRestored, updateCompatible, filamentPicksCommitted } from "./presets";
import { slicer } from "./slicer";
import { notifications } from "../notifications/center";
import { decodeOptions, decodeSettings } from "./typedSettings";
import { invalidatedSlices, useApp } from "./store";

export interface TemperatureCalibrationParams {
  start: number;
  end: number;
  resize: boolean;
  testModel: number;
}

export interface FlowRateCalibrationParams {
  linear: boolean;
  pass: 1 | 2;
  pattern: "archimedean" | "monotonic";
}

export interface PressureAdvanceCalibrationParams {
  mode: "tower" | "line" | "pattern";
  start: number;
  end: number;
  step: number;
  printNumbers: boolean;
  accelerations: number[];
  speeds: number[];
}

interface CalibrationMode<Params> {
  title: (params: Params) => string;
  filename: (params: Params) => string;
  directory: string;
  missing: (params: Params, filename: string) => string;
  create: (
    model: Uint8Array,
    filename: string,
    catalog: PresetCatalog,
    profiles: ProfileSelection,
    options: ProfileSliceOptions,
    params: Params,
  ) => Promise<PlaterSession>;
}

async function startCalibration<Params>(params: Params, mode: CalibrationMode<Params>) {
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
    const filename = mode.filename(params);
    const response = await fetch(new URL(`calib/${mode.directory}/${filename}`, document.baseURI));
    if (!response.ok) throw new Error(mode.missing(params, filename));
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
    const preset_edits = await presetEdits(
      useApp.getState().filamentDrafts,
      useApp.getState().printerDraft,
      selection.printer,
    );
    plater = await mode.create(
      model,
      filename,
      catalog,
      profiles,
      {
        seed: 0,
        placement: "none",
        overrides,
        ...(preset_edits.length ? { preset_edits } : {}),
      },
      params,
    );
    if (!isCurrent()) {
      void plater.free();
      plater = null;
      return;
    }
    await installVendors(plater);
    const scene = await plater.scene();
    const invalid = await plater.invalidValues();
    const edits = await plater.takeCalibrationEdits();
    const calibrationNotices = await plater.takeCalibrationNotices();
    for (const text of calibrationNotices) {
      notifications.publish({ type: "calibration", level: "regular", text });
    }
    const defs = useApp.getState().configDefs;
    const typedSettings = scene.settings && defs ? await decodeSettings(defs, scene.settings) : null;
    const decodeEdit = async (edit: { values: OptionMap } | undefined): Promise<ConfigOverrides> => {
      if (!edit) return {};
      const decoded = defs ? await decodeOptions(defs, edit.values) : {};
      return { ...(edit.values as ConfigOverrides), ...decoded };
    };
    const processDraft = await decodeEdit(edits?.process);
    const printerDraft = await decodeEdit(edits?.printer);
    const filamentDraft = await decodeEdit(edits?.filament);
    const previous = useApp.getState().plater;
    const session = plater;
    plater = null;
    useApp.setState(({ slice }) => ({
      presetSelection: { ...selection, filamentProject: undefined },
      file: { kind: "model", name: mode.title(params), bytes: model, decisions: {} },
      scene,
      plater: session,
      currentPlate: 0,
      arrange: null,
      arrangeError: undefined,
      orienting: false,
      orientError: undefined,
      processDraft: { ...initial.processDraft, ...processDraft },
      printerDraft: { ...initial.printerDraft, ...printerDraft },
      filamentDrafts: edits?.filament
        ? {
            ...initial.filamentDrafts,
            [edits.filament.name]: { ...(initial.filamentDrafts[edits.filament.name] ?? {}), ...filamentDraft },
          }
        : initial.filamentDrafts,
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

/** `Temp_Calibration_Dlg::on_start` → `Plater::calib_temp`; the model is fetched only when accepted. */
export function startTemperatureCalibration(params: TemperatureCalibrationParams) {
  return startCalibration(params, {
    title: () => "Nozzle temperature test",
    filename: (modeParams) =>
      modeParams.testModel >= 1
        ? `belt_temp_tower_${Math.round(modeParams.start)}_${Math.round(modeParams.end)}.stl`
        : "temperature_tower.drc",
    directory: "temperature_tower",
    missing: (modeParams, filename) =>
      modeParams.testModel >= 1
        ? `No belt temperature tower is available for the range ${Math.round(modeParams.start)} to ${Math.round(modeParams.end)}℃. Use a range the tower models cover, for example 230 to 190.`
        : `Could not load calibration model ${filename}`,
    create: (model, filename, catalog, profiles, options, modeParams) =>
      slicer.createTemperatureCalibrationSession(
        model,
        filename,
        catalog,
        profiles,
        options,
        Math.round(modeParams.start),
        Math.round(modeParams.end),
        modeParams.resize,
        modeParams.testModel,
      ),
  });
}

/** `PA_Calibration_Dlg::on_start` → `Plater::calib_pa` Tower/Line/Pattern paths. */
export function startPressureAdvanceCalibration(params: PressureAdvanceCalibrationParams) {
  return startCalibration(params, {
    title: () => "Pressure Advance Test",
    filename: (modeParams) => (modeParams.mode === "tower" ? "tower_with_seam.drc" : "pressure_advance_test.drc"),
    directory: "pressure_advance",
    missing: (_params, filename) => `Could not load calibration model ${filename}`,
    create: (model, filename, catalog, profiles, options, modeParams) =>
      slicer.createPressureAdvanceCalibrationSession(
        model,
        filename,
        catalog,
        profiles,
        options,
        modeParams.start,
        modeParams.end,
        modeParams.step,
        modeParams.mode,
        modeParams.printNumbers,
        modeParams.accelerations,
        modeParams.speeds,
      ),
  });
}

/** `FlowRateCalibrationDialog::on_start` → `Plater::calib_flowrate`; the model is fetched only when accepted. */
export function startFlowRateCalibration(params: FlowRateCalibrationParams) {
  return startCalibration(params, {
    title: (modeParams) => {
      if (!modeParams.linear) return `Flowrate Test - Pass${modeParams.pass}`;
      return modeParams.pass === 2
        ? "Orca YOLO Flow Calibration - Perfectionist version"
        : "Orca YOLO Flow Calibration";
    },
    filename: (modeParams) => {
      if (modeParams.linear) {
        return modeParams.pass === 2 ? "Orca-LinearFlow_fine.3mf" : "Orca-LinearFlow.3mf";
      }
      return modeParams.pass === 2 ? "flowrate-test-pass2.3mf" : "flowrate-test-pass1.3mf";
    },
    directory: "filament_flow",
    missing: (_modeParams, filename) => `Could not load calibration model ${filename}`,
    create: (model, filename, catalog, profiles, options, modeParams) =>
      slicer.createFlowRateCalibrationSession(
        model,
        filename,
        catalog,
        profiles,
        options,
        modeParams.linear,
        modeParams.pass,
        modeParams.pattern,
      ),
  });
}
