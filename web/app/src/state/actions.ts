import type { OptionValue, PlaterSession, SliceResult, SlicingStatus } from "@ares-slicer/wasm";
import { moveThumb, switchOneLayer } from "../preview/layerRange";
import { loadArrangeSettings, readArrangeSettings } from "./arrange";
import { importThreeMf, importMessage, GEOMETRY_PRESETS_REQUIRED } from "./threeMfImport";
import { saveConfig } from "./persistence";
import { presetCatalog } from "./presetCatalog";
import { installVendors, presetSliceBlocker, selectPrinter, sessionRestored, updateCompatible } from "./presets";
import { mayReplaceProcess, setProcessOverride } from "./processDraft";
import { overrideTokens, sliceWithPresets } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { stlSessionOpened } from "./stlSession";
import { updatePrinterPanel } from "./printer";
import { slicer } from "./slicer";
import { recoverSession } from "./engineRecovery";
import { decodeSettings } from "./typedSettings";
import {
  DEFAULT_PREVIEW,
  invalidatedSlices,
  type PreviewView,
  type SlicedPlate,
  type Theme,
  type Thumb,
  useApp,
  type ViewMode,
} from "./store";

const configDefs = slicer.printConfigDef().then(({ options }) => {
  const defs = new Map(options.map((def) => [def.key, def]));
  // The startup selection reads them (printerBedType).
  useApp.setState({ configDefs: defs });
  return defs;
});
// GUI_App::on_init_inner shows the main frame only after load_presets selected the stored presets
// (GUI_App.cpp:3713): the app reads ready, which opens files to the user, after the startup selection.
// presets.ts evaluates after this module (it imports printer.ts, which imports this one), so the
// restore promise is read once the definitions arrive.
configDefs
  .then(() => sessionRestored)
  .then(
    () => {
      useApp.setState({ engine: "ready" });
      void recoverSession();
    },
    (error: Error) => useApp.setState({ engine: "error", engineError: error.message }),
  );

export function setTheme(theme: Theme) {
  saveConfig({ theme });
  useApp.setState({ theme });
}

export function setMode(mode: ViewMode) {
  saveConfig({ mode });
  useApp.setState({ mode });
}

export function showFieldError(fieldError: { key: string; message: string } | null) {
  useApp.setState({ fieldError });
}

let stlImports = 0;
let stepImports = 0;

async function openStepImport(file: File) {
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    useApp.setState({ stepImport: { id: ++stepImports, name: file.name, bytes }, loadError: undefined });
  } catch (error) {
    useApp.setState({ loadError: (error as Error).message });
  }
}

/** Shared picker/drop entry (`Plater::add_model`, Plater.cpp:16670–16692). */
export function importFiles(files: File[]) {
  if (!files.length) return;
  if (files.length === 1) {
    if (/\.(step|stp)$/i.test(files[0].name)) void openStepImport(files[0]);
    else if (/\.3mf$/i.test(files[0].name) && useApp.getState().scene?.objects.length)
      useApp.setState({ pendingImportFile: files[0] });
    else void importFile(files[0]);
  } else if (files.every((file) => /\.stl$/i.test(file.name)))
    useApp.setState({ stlImport: { id: ++stlImports, files }, loadError: undefined });
  else useApp.setState({ loadError: "multiple inputs must all be STL files" });
}

export async function importFile(file: File, strategy = 30) {
  if (!/\.(3mf|stl|step|stp)$/i.test(file.name)) {
    useApp.setState({ loadError: `${file.name} is not a 3MF, STL, or STEP file` });
    return;
  }
  useApp.setState({ loadingFile: true, loadError: undefined, loadWarning: undefined, saveError: undefined });
  let pending: PlaterSession | null = null;
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    // GUI_App::on_init_inner selects the stored presets before the plater takes a file (GUI_App.cpp:3713).
    await sessionRestored;
    const imported = /\.3mf$/i.test(file.name) ? await importThreeMf(bytes, file.name, strategy) : null;
    const plater = imported?.session ?? null;
    pending = plater;
    if (plater) await installVendors(plater);
    const scene = plater ? await plater.scene() : await slicer.loadScene(bytes);
    const loadWarning =
      [substitutionsWarning(scene.substitutedSettings), plater && invalidValuesWarning(await plater.invalidValues())]
        .filter(Boolean)
        .join("\n\n") || undefined;
    const typedSettings = scene.settings && (await decodeSettings(await configDefs, scene.settings));
    const arrange = plater ? await readArrangeSettings(plater) : null;
    // A 3MF's config replaces the current presets (Plater.cpp:9514-9515, :9623).
    const projectPresets = imported?.info.effective_strategy === "project";
    if (projectPresets && !(await mayReplaceProcess(undefined))) {
      void plater?.free();
      return;
    }
    const previous = useApp.getState().plater;
    const selection = useApp.getState().presetSelection;
    const geometry = imported?.info.effective_strategy === "geometry";
    // Plater.cpp:9451–9622 only loads the project presets when config was loaded.
    useApp.setState({
      presetSelection: geometry
        ? selection
        : !projectPresets && selection
          ? { ...selection, filamentProject: undefined }
          : null,
      ...(projectPresets ? { compatible: null, printerPanel: null, processDraft: {} } : {}),
      file: { kind: "single", name: file.name, bytes },
      scene,
      plater,
      currentPlate: 0,
      arrange,
      importMessage: imported ? importMessage(imported.info) : undefined,
      arrangeError: undefined,
      plateSlices: {},
      typedSettings,
      selectedObject: null,
      selectedInstance: null,
      filamentSelection: [],
      overrides: geometry ? useApp.getState().overrides : {},
      slice: { status: "idle" },
      loadWarning,
    });
    pending = null;
    void previous?.free();
    if (plater) await loadArrangeSettings(plater);
    // A model file keeps the selection, and its filament count can add slots.
    if (projectPresets) await selectPrinter(null);
    else if (!geometry && selection) await updateCompatible();
    else if (!selection) await updatePrinterPanel();
  } catch (error) {
    void pending?.free();
    const message = (error as Error).message;
    useApp.setState({
      loadError: message.endsWith("3MF geometry import requires explicit current profile selection")
        ? GEOMETRY_PRESETS_REQUIRED
        : message,
    });
  } finally {
    useApp.setState({ loadingFile: false });
  }
}

/**
 * Plater::new_project (Plater.cpp:16064) with the Keep answer: the model, its plates and slices go, the
 * selected presets and their edits stay. An opened 3MF's own presets go with its scene.
 */
export async function newProject() {
  const { plater, presetSelection: selection } = useApp.getState();
  useApp.setState({
    ...(selection
      ? { presetSelection: { ...selection, filamentProject: undefined } }
      : { compatible: null, printerPanel: null }),
    file: null,
    scene: null,
    plater: null,
    currentPlate: 0,
    arrange: null,
    arrangeError: undefined,
    plateSlices: {},
    typedSettings: null,
    selectedObject: null,
    selectedInstance: null,
    filamentSelection: [],
    slice: { status: "idle" },
    loadError: undefined,
    saveError: undefined,
    loadWarning: undefined,
  });
  void plater?.free();
  if (selection) await updateCompatible();
}

function substitutionsWarning(keys: readonly string[] | undefined) {
  if (!keys?.length) return undefined;
  return `Some 3MF settings were replaced while opening this project:\n${keys.map((key) => `- ${key}`).join("\n")}`;
}

/** Plater.cpp:9474-9479: the warning text of a project's invalid values, if any. */
function invalidValuesWarning(values: Record<string, string>) {
  const entries = Object.entries(values);
  if (entries.length === 0) return undefined;
  const lines = entries.map(([key, message]) => `-${key}: ${message}\n`).join("");
  return `Invalid values found in the 3MF:\n${lines}\nPlease correct them in the Param tabs`;
}

export function selectObject(id: number | null) {
  useApp.setState({
    selectedObject: id,
    selectedInstance: null,
    filamentSelection: id === null ? [] : [{ object: id }],
  });
}

/** Slices the current plate ("Slice plate", BackgroundSlicingProcess::start in the worker). */
export async function slicePlate() {
  await slicePlates([useApp.getState().currentPlate]);
}

/**
 * "Slice all" (Plater::priv::on_action_slice_all, Plater.cpp:10176-10197): selects and slices
 * each plate in turn, ending on the last; plates without instances have nothing to slice.
 */
export async function sliceAllPlates() {
  const { scene } = useApp.getState();
  await slicePlates(scene?.plates.flatMap(({ instances }, index) => (instances.length ? [index] : [])) ?? []);
}

async function slicePlates(indices: number[]) {
  const initial = useApp.getState();
  if (!initial.file || !initial.scene || initial.slice.status === "slicing" || indices.length === 0) return;
  if (initial.presetSelection && presetSliceBlocker(initial.presetSelection, initial.scene)) return;
  const firstStartedAt = performance.now();
  useApp.setState({
    currentPlate: indices[0],
    slice: { status: "slicing", startedAt: firstStartedAt },
    arrangeError: undefined,
  });
  const opened = stlSessionOpened();
  await opened;
  const { file, scene, overrides, processDraft, presetSelection, plater } = useApp.getState();
  if (!file || !scene || (presetSelection && presetSliceBlocker(presetSelection, scene))) {
    useApp.setState({ slice: { status: "idle" } });
    return;
  }
  const superseded = () => {
    const current = useApp.getState();
    return (
      current.file !== file ||
      stlSessionOpened() !== opened ||
      (presetSelection && (current.presetSelection !== presetSelection || current.processDraft !== processDraft))
    );
  };
  for (const [pos, index] of indices.entries()) {
    const startedAt = pos === 0 ? firstStartedAt : performance.now();
    if (pos > 0) {
      useApp.setState({ currentPlate: index, slice: { status: "slicing", startedAt }, arrangeError: undefined });
    }
    const plate = scene.plates[index]?.id;
    const onStatus = (progress: SlicingStatus) =>
      useApp.setState(({ slice: running }) =>
        running.status === "slicing" && running.startedAt === startedAt && !superseded()
          ? { slice: { ...running, progress } }
          : {},
      );
    try {
      let result: SliceResult;
      if (presetSelection) {
        result = await sliceWithPresets(file, scene, presetSelection, processDraft, plate, onStatus);
      } else if (file.kind === "stl-batch" || file.kind === "step") {
        result = await plater!.slice(plate, await overrideTokens(overrides), onStatus);
      } else if (plater) {
        const tokens = await overrideTokens(overrides);
        result = await plater.sliceWithProfiles(
          await presetCatalog(),
          FROM_PROJECT,
          { plate, seed: 0, placement: "none", overrides: tokens, render_thumbnails: true },
          onStatus,
        );
      } else {
        result = await slicer.sliceStl(file.bytes);
      }
      if (useApp.getState().file !== file) return;
      // Plater.cpp:11402-11466: applying a new config invalidates a running slice.
      if (superseded()) {
        useApp.setState({ slice: { status: "idle" } });
        return;
      }
      setSliceResult(result, performance.now() - startedAt);
      useApp.setState(({ plateSlices, slice: done }) => ({
        plateSlices: { ...plateSlices, [index]: done as SlicedPlate },
      }));
    } catch (error) {
      if (useApp.getState().file === file) {
        useApp.setState({
          slice: superseded() ? { status: "idle" } : { status: "error", error: (error as Error).message },
        });
      }
      return;
    }
  }
}

/** `<project>_plate_<n>.gcode` of plate `index`, the current plate by default. */
export function gcodeFileName(index = useApp.getState().currentPlate): string {
  const { file, scene } = useApp.getState();
  const stem = file?.name.replace(/\.(3mf|stl|step|stp)$/i, "") ?? "plate";
  return `${stem}_plate_${scene?.plates[index]?.id ?? 1}.gcode`;
}

export function download(bytes: Uint8Array<ArrayBuffer>, name: string, type = "text/x-gcode") {
  const url = URL.createObjectURL(new Blob([bytes], { type }));
  const link = document.createElement("a");
  link.href = url;
  link.download = name;
  link.click();
  URL.revokeObjectURL(url);
}

export function exportGcode() {
  const { slice } = useApp.getState();
  if (slice.status === "done") download(slice.gcode, gcodeFileName());
}

/** Saves every sliced plate's G-code, one file per plate. */
export function exportAllGcode() {
  for (const [index, { gcode }] of Object.entries(useApp.getState().plateSlices))
    download(gcode, gcodeFileName(Number(index)));
}

/** Shows a slice result and resets the preview to every layer (GCodeViewer::load). */
export function setSliceResult({ gcode, toolpaths }: SliceResult, elapsedMs: number) {
  const top = Math.max(0, (toolpaths?.layerZs.length ?? 1) - 1);
  useApp.setState({
    slice: { status: "done", gcode, toolpaths, elapsedMs },
    // IMSlider::SetSelectionSpan resets the saved one layer to the middle.
    preview: {
      ...DEFAULT_PREVIEW,
      layers: [0, top],
      oneLayerValue: Math.floor(top / 2),
      visibleOptions: toolpaths?.visibleOptions ?? 0,
      // The view type is a viewer setting a new G-code keeps.
      viewType: useApp.getState().preview.viewType,
    },
  });
}

function lastLayer() {
  const { slice } = useApp.getState();
  return slice.status === "done" && slice.toolpaths ? slice.toolpaths.layerZs.length - 1 : 0;
}

/** Moves a layer slider thumb and makes it the active one. */
export function moveLayerThumb(thumb: Thumb, layer: number) {
  useApp.setState(({ preview }) => ({
    preview: { ...moveThumb(preview, thumb, layer, lastLayer()), selection: thumb },
  }));
}

/**
 * Moves the active thumb by `delta` layers: canvas arrows (GLCanvas3D::on_key)
 * and the wheel (IMSlider::on_mouse_wheel, which also saves the one layer).
 */
export function stepLayers(delta: number, wheel: boolean) {
  useApp.setState(({ preview }) => {
    const thumb = preview.oneLayer ? 1 : preview.selection;
    const next = moveThumb(preview, thumb, preview.layers[thumb] + delta, lastLayer());
    return { preview: wheel && preview.oneLayer ? { ...next, oneLayerValue: next.layers[1] } : next };
  });
}

/** Moves the upper layer thumb by `delta` (GLCanvas3D::on_key Left/Right past the moves slider ends). */
export function stepTopLayer(delta: number) {
  useApp.setState(({ preview }) => ({ preview: moveThumb(preview, 1, preview.layers[1] + delta, lastLayer()) }));
}

export function toggleOneLayer() {
  useApp.setState(({ preview }) => ({ preview: switchOneLayer(preview, lastLayer()) }));
}

/** GUI_App::toggle_show_gcode_window, persisted like `show_gcode_window`. */
export function toggleGcodeWindow() {
  const gcodeWindow = !useApp.getState().gcodeWindow;
  saveConfig({ gcodeWindow });
  useApp.setState({ gcodeWindow });
}

export function setPreview(patch: Partial<PreviewView>) {
  useApp.setState(({ preview }) => ({ preview: { ...preview, ...patch } }));
}

/**
 * Edits one process option; `undefined` or the project value drops the edit.
 * Any edit invalidates the current slice, as a config change does in
 * `Plater::on_config_change`.
 */
export function setOverride(key: string, value: OptionValue | undefined, original: unknown) {
  const process = useApp.getState().presetSelection?.process;
  if (process) {
    setProcessOverride(process, key, value, original);
    return;
  }
  useApp.setState(({ overrides, slice }) => {
    const next = { ...overrides };
    if (value === undefined || JSON.stringify(value) === JSON.stringify(original)) delete next[key];
    else next[key] = value;
    return { overrides: next, ...invalidatedSlices(slice) };
  });
}
export function resetOverrides() {
  useApp.setState(({ presetSelection, slice }) => ({
    ...(presetSelection?.process ? { processDraft: {} } : { overrides: {} }),
    ...invalidatedSlices(slice),
  }));
}
