import type { CadImportOptions, PlaterSession } from "@ares-slicer/wasm";
import { loadArrangeSettings } from "./arrange";
import { beginSessionImport, handOffPreviousSession, openStepImport } from "./importSession";
import { currentPreferences } from "./preferenceActions";
import { saveConfig, storedConfig } from "./persistence";
import { filamentPicksCommitted, installVendors, sessionRestored, updateCompatible } from "./presets";
import { updatePrinterPanel } from "./printer";
import { slicer } from "./slicer";
import { useApp } from "./store";

/** Deflection bounds and defaults (`StepMeshDialog.cpp:42-45, 71-85, 313-314`, `AppConfig.cpp:699-706`). */
export const STEP_LINEAR_MIN = 0.001;
export const STEP_LINEAR_MAX = 0.1;
export const STEP_LINEAR_STEP = 0.001;
export const STEP_ANGLE_MIN = 0.01;
export const STEP_ANGLE_MAX = 1.0;
export const STEP_ANGLE_STEP = 0.01;

export const DEFAULT_STEP_IMPORT: CadImportOptions = {
  linearDeflection: 0.003,
  angleDeflection: 0.5,
  splitCompound: false,
};

/** `StepMeshDialog::validate_number_range` (`StepMeshDialog.cpp:71-85`). */
export function parseDeflection(raw: string, min: number, max: number): number | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  const value = Number(trimmed);
  if (!Number.isFinite(value) || value < min || value > max) return null;
  return value;
}

export function savedStepImportOptions(): CadImportOptions {
  return storedConfig.stepImport ? { ...storedConfig.stepImport } : { ...DEFAULT_STEP_IMPORT };
}

/** `StepMeshDialog.cpp:318-322`: persists deflection defaults (3 dp linear, 2 dp angle) and split toggle. */
export function saveStepImportDefaults(options: CadImportOptions) {
  saveConfig({
    stepImport: {
      linearDeflection: Number(options.linearDeflection.toFixed(3)),
      angleDeflection: Number(options.angleDeflection.toFixed(2)),
      splitCompound: options.splitCompound,
    },
  });
}

/** Opens a STEP file: its parameters dialog when enabled, else the saved defaults directly (`Plater.cpp:9837`). */
export function openStepFile(file: File) {
  if (currentPreferences().enableStepMeshSetting) {
    void file.arrayBuffer().then(
      (buffer) => {
        const bytes = new Uint8Array(buffer);
        void openStepImport(file).then((options) => {
          if (options) void importStepFile({ name: file.name, bytes }, options);
        });
      },
      (error: Error) => useApp.setState({ loadError: error.message }),
    );
    return;
  }
  void file.arrayBuffer().then(
    (buffer) => importStepFile({ name: file.name, bytes: new Uint8Array(buffer) }, savedStepImportOptions()),
    (error: Error) => useApp.setState({ loadError: error.message }),
  );
}

/** Replace the loaded project only after the STEP model loads into a plater session with `options`. */
export async function importStepFile(file: { name: string; bytes: Uint8Array }, options: CadImportOptions) {
  const isCurrent = beginSessionImport();
  useApp.setState({ loadingFile: true, loadError: undefined, loadWarning: undefined, saveError: undefined });
  let candidate: PlaterSession | undefined;
  try {
    await sessionRestored;
    // A pending filament pick commits before the load reads the selection, as its event ends before this one.
    await filamentPicksCommitted();
    if (!isCurrent()) return;
    candidate = await slicer.createPlaterSessionFromStep(file.bytes, file.name, options);
    if (!isCurrent()) return;
    await installVendors(candidate);
    const scene = await candidate.scene();
    if (!isCurrent()) return;
    const previous = useApp.getState().plater;
    const plater = candidate;
    useApp.setState({
      file: { kind: "step", name: file.name, bytes: file.bytes, options },
      previewOnly: null,
      scene: { ...scene, format: "step", settings: null },
      sessionSettings: scene.settings ?? null,
      plater,
      currentPlate: 0,
      arrange: null,
      arrangeError: undefined,
      plateTicksError: undefined,
      plateSlices: {},
      plateErrors: {},
      allPlatesStats: false,
      typedSettings: null,
      selectedObject: null,
      selectedInstance: null,
      filamentSelection: [],
      optionJump: null,
      overrides: {},
      slice: { status: "idle" },
      loadWarning: undefined,
    });
    candidate = undefined;
    // A model load keeps the edited printer's nozzle stats.
    await handOffPreviousSession(plater, previous, true);
    if (!isCurrent()) return;
    await loadArrangeSettings(plater);
    if (!isCurrent()) return;
    if (useApp.getState().presetSelection) await updateCompatible();
    else await updatePrinterPanel();
  } catch (error) {
    if (isCurrent()) useApp.setState({ loadError: (error as Error).message });
  } finally {
    void candidate?.free();
    if (isCurrent()) useApp.setState({ loadingFile: false });
  }
}
