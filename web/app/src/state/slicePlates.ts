import { sliceAll } from "@ares-slicer/wasm";
import type { ConfigOverrides, Scene, SliceAllRequest, SliceResult, SlicingStatus } from "@ares-slicer/wasm";
import { allPlatesState } from "./allPlatesState";
import { drawTip } from "./dailyTip";
import { flushEmbossText } from "./embossController";
import { liveValidationHasError } from "./liveValidation";
import { confirmImexWarnings } from "./imexWarnings";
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

/** `on_action_slice_plate` / `on_action_slice_all`: asks the question, starts the slice and returns whether it was started. */
export async function startSlice(scope: "plate" | "all"): Promise<boolean> {
  if (!(await confirmImexWarnings(scope))) return false;
  void (scope === "plate" ? slicePlate() : sliceAllPlates());
  return true;
}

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

async function slicePlates(indices: number[]) {
  await flushEmbossText();
  const initial = useApp.getState();
  if (
    !initial.file ||
    !initial.scene ||
    initial.printerSelectionPending ||
    initial.slice.status === "slicing" ||
    indices.length === 0
  )
    return;
  if (initial.presetSelection && presetSliceBlocker(initial.presetSelection, initial.scene)) return;
  const engines = sliceEngines(indices.length, {
    cores: navigator.hardwareConcurrency,
    memoryGb: deviceMemoryGb(),
    touch: isTouchDevice(),
  });
  const firstStartedAt = performance.now();
  // on_slicing_began (Plater.cpp:13320) draws a tip and closes its window.
  drawTip();
  useApp.setState({
    dailyTipsOpen: false,
    currentPlate: indices[0],
    slice: { status: "slicing", startedAt: firstStartedAt },
    arrangeError: undefined,
    plateTicksError: undefined,
    exportError: undefined,
    saveError: undefined,
  });
  const opened = stlSessionOpened();
  await opened;
  await filamentPicksCommitted();
  await sessionConfigApplied();
  const state = useApp.getState();
  const { file, scene, overrides, processDraft, presetSelection, plater } = state;
  if (!file || !scene || (presetSelection && presetSliceBlocker(presetSelection, scene)) || !plater) {
    useApp.setState({ slice: { status: "idle" } });
    return;
  }
  const superseded = () => {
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
  const sorted = [...indices].sort((left, right) => left - right);
  const plateIds = sorted.map((index) => scene.plates[index]?.id ?? index + 1);
  const indexByPlate = new Map(plateIds.map((plate, position) => [plate, sorted[position]!]));
  const allowMixTemp = currentPreferences().enableHighLowTempMixedPrinting;
  let request: SliceAllRequest;
  try {
    request = await sliceRequest(file, scene, presetSelection, processDraft, overrides, plateIds[0]!, allowMixTemp);
  } catch (error) {
    if (useApp.getState().file === file) {
      useApp.setState({
        slice: { status: "error", error: error instanceof Error ? error.message : String(error), warnings: [] },
      });
    }
    return;
  }
  if (superseded()) {
    useApp.setState({ slice: { status: "idle" } });
    return;
  }
  const active = new Set(sorted);
  let shown = sorted[0]!;
  const plateStartedAt = new Map<number, number>();
  const controller = new AbortController();
  const unsubscribe = useApp.subscribe(() => {
    if (superseded()) controller.abort();
  });
  const onStatus = (plate: number, progress: SlicingStatus) => {
    const index = indexByPlate.get(plate);
    if (index === undefined) return;
    if (!plateStartedAt.has(index)) plateStartedAt.set(index, performance.now());
    if (index !== shown) return;
    useApp.setState(({ slice: running }) =>
      running.status === "slicing" && running.startedAt === firstStartedAt && !superseded()
        ? { slice: { ...running, progress } }
        : {},
    );
  };
  const onPlate = (plate: number, answer: SliceResult | Error) => {
    const index = indexByPlate.get(plate);
    if (index === undefined || controller.signal.aborted || superseded()) return;
    const startedAt = plateStartedAt.get(index) ?? firstStartedAt;
    applySliceOutcome(index, answer, performance.now() - startedAt, false);
    active.delete(index);
    if (active.size === 0) return;
    const next = sorted.find((candidate) => active.has(candidate))!;
    if (next !== shown) {
      shown = next;
      useApp.setState({
        currentPlate: next,
        slice: { status: "slicing", startedAt: firstStartedAt },
        exportFinishedNotice: undefined,
      });
    }
  };
  try {
    await sliceAll(plater, plateIds, {
      engines,
      request,
      signal: controller.signal,
      onStatus,
      onPlate,
    });
    if (superseded()) {
      useApp.setState({ slice: { status: "idle" } });
      return;
    }
    const last = sorted[sorted.length - 1]!;
    useApp.setState({ currentPlate: last });
    const finished = useApp.getState();
    const lastSlice = finished.plateSlices[last];
    const lastError = finished.plateErrors[last];
    if (lastError) {
      useApp.setState({ slice: lastError });
    } else if (lastSlice) {
      if (lastSlice.toolpaths) await plater.preview(scene.plates[last]?.id ?? last + 1);
      if (useApp.getState().file !== file) return;
      if (superseded()) {
        useApp.setState({ slice: { status: "idle" } });
        return;
      }
      applySliceOutcome(last, lastSlice, lastSlice.elapsedMs, true);
    }
  } catch (error) {
    if (controller.signal.aborted || superseded()) {
      useApp.setState(({ slice: running }) =>
        running.status === "slicing" && running.startedAt === firstStartedAt ? { slice: { status: "idle" } } : {},
      );
      return;
    }
    if (useApp.getState().file === file) {
      useApp.setState({
        slice: { status: "error", error: error instanceof Error ? error.message : String(error), warnings: [] },
      });
    }
  } finally {
    unsubscribe();
  }
}
