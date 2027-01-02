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
import { beginSessionImport } from "./importSession";
import { invalidValuesWarning } from "./loadText";
import { confirmUnsavedProject } from "./projectClose";
import { confirmPresetChanges } from "./unsavedProject";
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

export interface MaxFlowCalibrationParams {
  start: number;
  end: number;
  step: number;
}

export interface VfaCalibrationParams {
  start: number;
  end: number;
  step: number;
  vfaLayerHeight: number;
  resize: boolean;
}

export interface InputShapingCalibrationParams {
  damping: boolean;
  start: number;
  end: number;
  freqStartX: number;
  freqEndX: number;
  freqStartY: number;
  freqEndY: number;
  shaperType: string;
  testModel: number;
}

export interface RetractionCalibrationParams {
  start: number;
  end: number;
  step: number;
}

export interface CorneringCalibrationParams {
  start: number;
  end: number;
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
  directory: (params: Params) => string;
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
  const initialSelection = initial.presetSelection;
  if (!initialSelection || !initialSelection.process || initialSelection.filaments.length === 0) {
    useApp.setState({ loadError: "Select a printer, process, and filament before calibrating." });
    return;
  }
  useApp.setState({ loadingFile: true, loadError: undefined, saveError: undefined, loadWarning: undefined });
  let plater: PlaterSession | null = null;
  let isCurrent = () => true;
  try {
    await sessionRestored;
    await filamentPicksCommitted();
    const filename = mode.filename(params);
    const response = await fetch(new URL(`calib/${mode.directory(params)}/${filename}`, document.baseURI));
    if (!response.ok) throw new Error(mode.missing(params, filename));
    const model = new Uint8Array(await response.arrayBuffer());
    if (!(await confirmUnsavedProject((saved) => confirmPresetChanges("newproject", saved)))) return;
    const current = useApp.getState();
    const selection = current.presetSelection;
    if (!selection || !selection.process || selection.filaments.length === 0) {
      useApp.setState({ loadError: "Select a printer, process, and filament before calibrating." });
      return;
    }
    const process = selection.process;
    isCurrent = beginSessionImport();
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
    const overrides = await overrideTokens({ ...current.processDraft, ...project });
    const preset_edits = await presetEdits(current.filamentDrafts, current.printerDraft, selection.printer);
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
    const invalidValues = invalidValuesWarning(invalid);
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
      processDraft: { ...current.processDraft, ...processDraft },
      printerDraft: { ...current.printerDraft, ...printerDraft },
      filamentDrafts: edits?.filament
        ? {
            ...current.filamentDrafts,
            [edits.filament.name]: { ...(current.filamentDrafts[edits.filament.name] ?? {}), ...filamentDraft },
          }
        : current.filamentDrafts,
      typedSettings,
      loadWarning: undefined,
      invalidValues,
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
    directory: () => "temperature_tower",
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
    directory: () => "pressure_advance",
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
    directory: () => "filament_flow",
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

/** `Retraction_Test_Dlg::on_start` → `Plater::calib_retraction`; the model is fetched only when accepted. */
export function startRetractionCalibration(params: RetractionCalibrationParams) {
  return startCalibration(params, {
    title: () => "Retraction",
    filename: () => "retraction_tower.drc",
    directory: () => "retraction",
    missing: (_params, filename) => `Could not load calibration model ${filename}`,
    create: (model, filename, catalog, profiles, options, modeParams) =>
      slicer.createRetractionCalibrationSession(
        model,
        filename,
        catalog,
        profiles,
        options,
        modeParams.start,
        modeParams.end,
        modeParams.step,
      ),
  });
}

/** `MaxVolumetricSpeed_Test_Dlg::on_start` → `Plater::calib_max_vol_speed`; the model is fetched only when accepted. */
export function startMaxFlowCalibration(params: MaxFlowCalibrationParams) {
  return startCalibration(params, {
    title: () => "Max volumetric speed test",
    filename: () => "SpeedTestStructure.drc",
    directory: () => "volumetric_speed",
    missing: (_params, filename) => `Could not load calibration model ${filename}`,
    create: (model, filename, catalog, profiles, options, modeParams) =>
      slicer.createMaxFlowCalibrationSession(
        model,
        filename,
        catalog,
        profiles,
        options,
        modeParams.start,
        modeParams.end,
        modeParams.step,
      ),
  });
}

/** `VFA_Test_Dlg::on_start` → `Plater::calib_VFA`; the model is fetched only when accepted. */
export function startVfaCalibration(params: VfaCalibrationParams) {
  return startCalibration(params, {
    title: () => "VFA test",
    filename: () => "vfa.drc",
    directory: () => "vfa",
    missing: (_params, filename) => `Could not load calibration model ${filename}`,
    create: (model, filename, catalog, profiles, options, modeParams) =>
      slicer.createVfaCalibrationSession(
        model,
        filename,
        catalog,
        profiles,
        options,
        modeParams.start,
        modeParams.end,
        modeParams.step,
        modeParams.vfaLayerHeight,
        modeParams.resize,
      ),
  });
}

/** `Input_Shaping_Freq_Test_Dlg::on_start` / `Input_Shaping_Damp_Test_Dlg::on_start`. */
export function startInputShapingCalibration(params: InputShapingCalibrationParams) {
  return startCalibration(params, {
    title: (modeParams) => (modeParams.damping ? "Input shaping Damping test" : "Input shaping Frequency test"),
    filename: (modeParams) => (modeParams.testModel >= 1 ? "fast_tower_test.drc" : "ringing_tower.drc"),
    directory: () => "input_shaping",
    missing: (_params, filename) => `Could not load calibration model ${filename}`,
    create: (model, filename, catalog, profiles, options, modeParams) =>
      slicer.createInputShapingCalibrationSession(model, filename, catalog, profiles, options, modeParams),
  });
}

/** `Cornering_Test_Dlg::on_start` → `Plater::Calib_Cornering`. */
export function startCorneringCalibration(params: CorneringCalibrationParams) {
  return startCalibration(params, {
    title: () => "Cornering test",
    filename: (modeParams) =>
      modeParams.testModel === 0
        ? "ringing_tower.drc"
        : modeParams.testModel === 1
          ? "fast_tower_test.drc"
          : "SCV-V2.drc",
    directory: (modeParams) => (modeParams.testModel >= 2 ? "cornering" : "input_shaping"),
    missing: (_params, filename) => `Could not load calibration model ${filename}`,
    create: (model, filename, catalog, profiles, options, modeParams) =>
      slicer.createCorneringCalibrationSession(model, filename, catalog, profiles, options, modeParams),
  });
}
