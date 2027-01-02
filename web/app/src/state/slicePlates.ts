import { sliceAll } from "@ares-slicer/wasm";
import type { ConfigOverrides, Scene, SliceAllRequest, SliceResult, SlicingStatus } from "@ares-slicer/wasm";
import { allPlatesState } from "./allPlatesState";
import { drawTip } from "./dailyTip";
import { flushEmbossText } from "./embossController";
import { liveValidationHasError } from "./liveValidation";
import { currentPreferences } from "./preferenceActions";
import { presetCatalog } from "./presetCatalog";
import { filamentPicksCommitted, presetSliceBlocker } from "./presets";
import { overrideTokens, presetEdits, profileSliceRequest } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { sessionConfigApplied } from "./sessionConfig";
import { sliceEngines } from "./sliceEngines";
import { applySliceOutcome } from "./sliceOutcome";
import { stlSessionOpened } from "./stlSession";
import { type ModelFile, type PresetSelection, useApp } from "./store";

/** Stops the running slice; set while one runs. */
let cancelRunning: (() => void) | undefined;
/** The progress panel's Cancel (`SlicingProgressNotification::on_cancel_button`). */
export const cancelSlicing = () => cancelRunning?.();

/** Slices the current plate ("Slice plate", BackgroundSlicingProcess::start in the worker). */
export async function slicePlate() {
  const { currentPlate, liveValidation } = useApp.getState();
  if (liveValidation?.plate === currentPlate && liveValidationHasError(liveValidation.result)) return;
  await slicePlates([currentPlate]);
}

/**
 * "Slice all" (Plater::priv::on_action_slice_all, Plater.cpp:10176-10197): selects and slices
 * each plate in turn, ending on the last; plates without instances have nothing to slice.
 */
export async function sliceAllPlates() {
  const { scene } = useApp.getState();
  const nonempty = scene?.plates.flatMap(({ instances }, index) => (instances.length ? [index] : [])) ?? [];
  if (nonempty.length > 1) useApp.setState({ allPlatesStats: true });
  await slicePlates(nonempty);
}

/** The plate toolbar's all-plates statistics item: select it and run Slice All (`GLCanvas3D.cpp:10780-10790`). */
export async function openAllPlatesStats() {
  const { scene, plateSlices, plateErrors, allPlatesStats, slice } = useApp.getState();
  if (!scene || slice.status === "slicing") return;
  const state = allPlatesState({
    plates: scene.plates,
    plateSlices,
    plateErrors,
    selected: allPlatesStats,
    slicing: false,
  });
  if (state.state === "failed") return;
  useApp.setState({ allPlatesStats: true });
  await sliceAllPlates();
}

const isTouchDevice = () => navigator.maxTouchPoints > 0 || window.matchMedia("(pointer: coarse)").matches;
const deviceMemoryGb = () => {
  const value = (navigator as Navigator & { deviceMemory?: number }).deviceMemory;
  return typeof value === "number" ? value : undefined;
};

async function sliceRequest(
  file: ModelFile,
  scene: Scene,
  presetSelection: PresetSelection | null,
  processDraft: ConfigOverrides,
  overrides: ConfigOverrides,
  plate: number,
  allowMixTemp: boolean,
): Promise<SliceAllRequest> {
  if (presetSelection) {
    const { profiles, request: options } = await profileSliceRequest(scene, presetSelection, processDraft, plate);
    return {
      kind: "profiles",
      catalog: await presetCatalog(),
      selection: profiles,
      options: { ...options, render_thumbnails: true },
    };
  }
  if (file.kind === "stl-batch" || file.kind === "step" || file.kind === "model") {
    return { kind: "project", overrides: await overrideTokens(overrides), allowMixTemp };
  }
  const edits = await presetEdits();
  const scoped = {
    overrides: await overrideTokens(overrides),
    ...(edits.length ? { preset_edits: edits } : {}),
  };
  return {
    kind: "profiles",
    catalog: await presetCatalog(),
    selection: FROM_PROJECT,
    options: {
      seed: 0,
      placement: "none",
      ...scoped,
      render_thumbnails: true,
      allow_mix_temp: allowMixTemp,
    },
  };
}

/** A running slice: when it began, how it is aborted, and how it ends without a result. */
type SliceRun = { startedAt: number; controller: AbortController; stop: () => void };

/** `on_slicing_began` (Plater.cpp:13320) draws a tip and closes its window. */
function beginSlice(firstPlate: number): SliceRun {
  const startedAt = performance.now();
  drawTip();
  useApp.setState({
    dailyTipsOpen: false,
    currentPlate: firstPlate,
    slice: { status: "slicing", startedAt },
    arrangeError: undefined,
    plateTicksError: undefined,
    exportError: undefined,
    saveError: undefined,
  });
  const controller = new AbortController();
  let canceled = false;
  cancelRunning = () => {
    canceled = true;
    controller.abort();
  };
  // A newer slice keeps its own state.
  const stop = () =>
    useApp.setState(({ slice }) =>
      slice.status === "slicing" && slice.startedAt === startedAt
        ? { slice: canceled ? { status: "idle", canceled: true } : { status: "idle" } }
        : {},
    );
  return { startedAt, controller, stop };
}

/** Shows each plate as it reports; the page follows the first plate still slicing. */
function plateReports(run: SliceRun, indexByPlate: Map<number, number>, superseded: () => boolean) {
  const order = [...indexByPlate.values()];
  const active = new Set(order);
  const plateStartedAt = new Map<number, number>();
  let shown = order[0]!;
  const onStatus = (plate: number, progress: SlicingStatus) => {
    const index = indexByPlate.get(plate);
    if (index === undefined || superseded()) return;
    if (!plateStartedAt.has(index)) plateStartedAt.set(index, performance.now());
    if (index !== shown) return;
    useApp.setState(({ slice }) =>
      slice.status === "slicing" && slice.startedAt === run.startedAt ? { slice: { ...slice, progress } } : {},
    );
  };
  const onPlate = (plate: number, answer: SliceResult | Error) => {
    const index = indexByPlate.get(plate);
    if (index === undefined || superseded()) return;
    applySliceOutcome(index, answer, performance.now() - (plateStartedAt.get(index) ?? run.startedAt), false);
    active.delete(index);
    const next = order.find((candidate) => active.has(candidate));
    if (next === undefined || next === shown) return;
    shown = next;
    useApp.setState({
      currentPlate: next,
      slice: { status: "slicing", startedAt: run.startedAt },
      exportFinishedNotice: undefined,
    });
  };
  return { onStatus, onPlate };
}

async function runSlice(run: SliceRun, indices: number[], engines: number) {
  const opened = stlSessionOpened();
  await opened;
  await filamentPicksCommitted();
  await sessionConfigApplied();
  const { file, scene, overrides, processDraft, presetSelection, plater } = useApp.getState();
  const blocked = presetSelection && scene && presetSliceBlocker(presetSelection, scene);
  if (run.controller.signal.aborted || !file || !scene || !plater || blocked) {
    run.stop();
    return;
  }
  const superseded = () => {
    if (run.controller.signal.aborted) return true;
    const current = useApp.getState();
    return Boolean(
      current.file !== file ||
      current.scene !== scene ||
      current.overrides !== overrides ||
      current.engineCrash !== undefined ||
      stlSessionOpened() !== opened ||
      (presetSelection && (current.presetSelection !== presetSelection || current.processDraft !== processDraft)),
    );
  };
  const unsubscribe = useApp.subscribe(() => {
    if (superseded()) run.controller.abort();
  });
  try {
    const sorted = [...indices].sort((left, right) => left - right);
    const plateIds = sorted.map((index) => scene.plates[index]?.id ?? index + 1);
    const indexByPlate = new Map(plateIds.map((plate, position) => [plate, sorted[position]!]));
    const allowMixTemp = currentPreferences().enableHighLowTempMixedPrinting;
    const request = await sliceRequest(
      file,
      scene,
      presetSelection,
      processDraft,
      overrides,
      plateIds[0]!,
      allowMixTemp,
    );
    if (superseded()) return;
    await sliceAll(plater, plateIds, {
      engines,
      request,
      signal: run.controller.signal,
      ...plateReports(run, indexByPlate, superseded),
    });
    if (superseded()) return;
    const last = sorted[sorted.length - 1]!;
    useApp.setState({ currentPlate: last });
    const { plateSlices, plateErrors } = useApp.getState();
    const result = plateSlices[last];
    const failure = plateErrors[last];
    if (failure) {
      useApp.setState({ slice: failure });
    } else if (result) {
      if (result.toolpaths) await plater.preview(plateIds[plateIds.length - 1]!);
      if (!superseded()) applySliceOutcome(last, result, result.elapsedMs, true);
    }
  } catch (error) {
    if (!superseded())
      useApp.setState({
        slice: { status: "error", error: error instanceof Error ? error.message : String(error), warnings: [] },
      });
  } finally {
    unsubscribe();
    if (superseded()) run.stop();
  }
}

export async function slicePlates(indices: number[]) {
  await flushEmbossText();
  const { file, scene, printerSelectionPending, slice, presetSelection } = useApp.getState();
  if (!file || !scene || printerSelectionPending || slice.status === "slicing" || indices.length === 0) return;
  if (presetSelection && presetSliceBlocker(presetSelection, scene)) return;
  const engines = sliceEngines(indices.length, {
    cores: navigator.hardwareConcurrency,
    memoryGb: deviceMemoryGb(),
    touch: isTouchDevice(),
  });
  try {
    await runSlice(beginSlice(indices[0]!), indices, engines);
  } finally {
    cancelRunning = undefined;
  }
}
