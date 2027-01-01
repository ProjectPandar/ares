import type {
  CadImportOptions,
  ModelFileDecisions,
  ModelFileInfo,
  PlaterLayout,
  PlaterSession,
  ProfileSliceOptions,
  Scene,
} from "@ares-slicer/wasm";
import { loadArrangeSettings } from "./arrange";
import { beginSessionImport, openStepImport } from "./importSession";
import { answerTooLarge, askFileDecisions, askMultiFileQuestion } from "./modelFileQuestions";
import { isStepFile, modelFileStem, unnamedProject } from "./modelFiles";
import { importStepFile, savedStepImportOptions } from "./stepImport";
import { seedNozzleCount } from "./nozzleCount";
import { applyRefreshed } from "./platerOps";
import { presetCatalog } from "./presetCatalog";
import { filamentPicksCommitted, installVendors, sessionRestored } from "./presets";
import { overrideTokens } from "./presetSlice";
import { currentThreeMfRequest, GEOMETRY_PRESETS_REQUIRED } from "./threeMfImport";
import { rememberOpenedModelSession } from "./stlSession";
import { slicer } from "./slicer";
import { loadedObjectsSelection } from "./selection";
import { type ModelFile, type PresetSelection, useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

type GeometryKind = "model" | "step" | "threeMf";
export const loadJobs = { current: 0 };

export type GeometryInput = {
  file: File | { name: string; bytes: Uint8Array };
  kind: GeometryKind;
  options?: CadImportOptions;
};
export type LoadOptions = {
  nameProject: boolean;
  nameFrom?: string;
};
export function errorText(error: unknown) {
  return (error instanceof Error ? error.message : String(error)).replace(
    "3MF geometry import requires explicit current profile selection",
    GEOMETRY_PRESETS_REQUIRED,
  );
}

async function readGeometryHandle(input: GeometryInput): Promise<{ handleId: number; info: ModelFileInfo }> {
  const { kind, options } = input;
  const { name } = input.file;
  const bytes = input.file instanceof File ? new Uint8Array(await input.file.arrayBuffer()) : input.file.bytes;
  if (kind === "step") return slicer.readStepGeometry(bytes, name, options ?? savedStepImportOptions());
  if (kind === "model") return slicer.readModelFileGeometry(bytes, name);
  const { catalogHandle, overrides, selection, currentCatalog } = await currentThreeMfRequest();
  if (!selection) throw new Error(GEOMETRY_PRESETS_REQUIRED);
  return slicer.readThreeMfGeometry(
    bytes,
    name,
    catalogHandle,
    selection,
    { seed: 0, overrides, placement: "none" },
    currentCatalog,
  );
}

function sceneFormat(inputs: readonly GeometryInput[]): Scene["format"] {
  const names = inputs.map(({ file }) => file.name);
  if (names.every((name) => /\.(step|stp)$/i.test(name))) return "step";
  if (names.some((name) => /\.3mf$/i.test(name))) return "3mf";
  const first = names[0]?.toLowerCase() ?? "";
  if (first.endsWith(".obj")) return "obj";
  if (first.endsWith(".amf")) return "amf";
  if (first.endsWith(".drc")) return "drc";
  return "stl";
}

async function readBatchFiles(inputs: readonly GeometryInput[]) {
  return Promise.all(
    inputs.map(async ({ file }) => ({
      name: file.name,
      bytes: file instanceof File ? new Uint8Array(await file.arrayBuffer()) : file.bytes,
    })),
  );
}

export async function emptyProfileRequest(selection: PresetSelection | null) {
  if (!selection?.process || selection.filaments.length === 0 || selection.filaments.some((filament) => !filament)) {
    throw new Error("3MF geometry import requires explicit current profile selection");
  }
  const options: ProfileSliceOptions = {
    plate: 1,
    seed: 0,
    placement: "center",
    overrides: selection.filamentProject ? await overrideTokens(selection.filamentProject) : undefined,
  };
  return {
    catalog: await presetCatalog(),
    profiles: { machine: selection.printer, process: selection.process, filaments: selection.filaments },
    options,
  };
}

export type RecoveryAnswers = {
  decisions: (ModelFileDecisions | undefined)[];
  stepOptions?: (CadImportOptions | undefined)[];
  multi?: { yes: boolean; autoDrop: boolean };
};

/** Whether the files were added. */
export async function addGeometryBatch(
  inputs: readonly GeometryInput[],
  mergeFiles: boolean,
  autoDrop: boolean,
  snapshot: string | null,
  initialPlater: PlaterSession | null,
  initialPrevious: ReadonlySet<number> | null,
  initialPlate: number,
  options: LoadOptions,
  askMulti = false,
  recovery?: RecoveryAnswers,
): Promise<boolean> {
  const job = ++loadJobs.current;
  // Files on the empty page open a session, which a later import or New Project replaces.
  const isOpen = initialPlater ? () => true : beginSessionImport();
  const isCurrent = () => job === loadJobs.current && isOpen();
  useApp.setState({ loadingFile: true, loadError: undefined, loadWarning: undefined, saveError: undefined });
  // GUI_App::on_init_inner selects the stored presets before the plater takes a file (GUI_App.cpp:3713).
  await sessionRestored;
  // A pending filament pick commits before the load reads the selection, as its event ends before this one.
  await filamentPicksCommitted();
  if (!isCurrent()) return false;
  const before = useApp.getState();
  let plater = initialPlater;
  let previous = initialPrevious ?? new Set<number>();
  let currentPlate = initialPlate;
  let candidate: PlaterSession | null = null;
  let candidateFile: ModelFile | null = null;
  let stateSet = false;
  let added = false;
  let snapshotTaken = false;
  const takeSnapshotIfNeeded = () => {
    if (snapshot === null) return;
    takeSnapshot(snapshot);
    snapshotTaken = true;
  };
  if (plater) takeSnapshotIfNeeded();
  const handles: { handleId: number; decisions: ModelFileDecisions }[] = [];
  let discardHandles = true;
  let colorsDropped = false;
  let lastError: string | null = null;
  let objectCount = 0;
  const savedDecisions: (ModelFileDecisions | undefined)[] = [];
  const savedStepOptions: (CadImportOptions | undefined)[] = [];
  try {
    for (const [inputIndex, input] of inputs.entries()) {
      let resolved = input;
      if (resolved.kind === "step" && !resolved.options) {
        if (recovery) {
          const saved = recovery.stepOptions?.[inputIndex];
          if (!saved) continue;
          resolved = { ...resolved, options: saved };
        } else {
          const chosen = await openStepImport(resolved.file as File);
          if (!chosen) continue;
          resolved = { ...resolved, options: chosen };
        }
      }
      savedStepOptions[inputIndex] = resolved.options;
      let handleId: number;
      let info: ModelFileInfo;
      try {
        ({ handleId, info } = await readGeometryHandle(resolved));
      } catch (error) {
        lastError = errorText(error);
        continue;
      }
      colorsDropped ||= info.colorsDropped;
      handles.push({ handleId, decisions: { mergeMultipart: false } });
      if (!isCurrent()) return false;
      const decisions = recovery?.decisions[inputIndex] ?? (await askFileDecisions(resolved.file.name, info));
      savedDecisions[inputIndex] = decisions;
      handles[handles.length - 1].decisions = decisions;
      objectCount += decisions.mergeMultipart ? 1 : Math.max(info.objectNames.length, 1);
    }
    if (!handles.length) {
      if (lastError) useApp.setState({ loadError: lastError });
      return false;
    }
    let merged = mergeFiles;
    let auto = autoDrop;
    if (askMulti && objectCount > 1) {
      if (recovery?.multi) {
        merged = recovery.multi.yes;
        auto = recovery.multi.autoDrop;
      } else {
        const answer = await askMultiFileQuestion();
        merged = answer?.yes === true;
        auto = answer?.autoDrop ?? true;
      }
    }
    if (!plater) {
      const { catalog, profiles, options: profileOptions } = await emptyProfileRequest(before.presetSelection);
      const opened = await slicer.createPlaterSessionEmptyWithProfiles(catalog, profiles, profileOptions);
      candidate = opened;
      await installVendors(opened);
      const scene = await opened.scene();
      if (!isCurrent()) return false;
      const files = await readBatchFiles(inputs);
      candidateFile = {
        kind: "stl-batch",
        name: files[0].name,
        files,
        choices: { asMultipart: merged, autoDrop: auto },
        decisions: savedDecisions,
        stepOptions: savedStepOptions,
      };
      useApp.setState({
        plater: opened,
        scene: { ...scene, format: sceneFormat(inputs), settings: null },
        sessionSettings: scene.settings ?? null,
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
        wipeTowerNotices: [],
        openingStlSession: false,
      });
      stateSet = true;
      await seedNozzleCount();
      plater = opened;
      previous = new Set();
      currentPlate = 0;
      takeSnapshotIfNeeded();
    } else if (!before.file && (before.scene?.objects.length ?? 0) === 0) {
      const files = await readBatchFiles(inputs);
      candidateFile = {
        kind: "stl-batch",
        name: files[0].name,
        files,
        choices: { asMultipart: merged, autoDrop: auto },
        decisions: savedDecisions,
        stepOptions: savedStepOptions,
      };
      useApp.setState({
        scene: { ...before.scene!, format: sceneFormat(inputs), settings: null },
        sessionSettings: before.sessionSettings ?? before.scene?.settings ?? null,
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
        wipeTowerNotices: [],
        openingStlSession: false,
      });
      stateSet = true;
      await seedNozzleCount();
      previous = new Set();
      currentPlate = 0;
      takeSnapshotIfNeeded();
    }
    const activePlater = plater;
    if (!activePlater) return false;
    let layout: PlaterLayout | null = null;
    if (handles.length > 1 && inputs.some(({ kind }) => kind === "threeMf")) {
      for (const handle of handles) {
        const prepared = await activePlater.prepareGeometryFiles([handle], false, true);
        layout = await activePlater.addGeometryFiles(prepared, await answerTooLarge(prepared.questions));
      }
      discardHandles = false;
    } else {
      const prepared = await activePlater.prepareGeometryFiles(handles, merged, auto);
      discardHandles = false;
      try {
        layout = await activePlater.addGeometryFiles(prepared, await answerTooLarge(prepared.questions));
      } catch (error) {
        await activePlater.discardGeometryFiles(prepared);
        throw error;
      }
    }
    if (!layout || useApp.getState().plater !== activePlater) return false;
    const refreshed = await applyRefreshed(activePlater, layout, currentPlate);
    if (!refreshed) return false;
    if (candidateFile) {
      const state = useApp.getState();
      if (state.presetSelection) {
        rememberOpenedModelSession();
      }
      await loadArrangeSettings(candidate ?? activePlater);
    }
    const created = refreshed.objects.filter(({ id }) => !previous.has(id));
    useApp.setState({
      ...(candidateFile ? { file: candidateFile } : {}),
      ...loadedObjectsSelection(created),
      loadWarning: colorsDropped ? "The colours were left out of this model." : undefined,
      loadError: lastError ?? undefined,
    });
    if (unnamedProject(before.projectName)) {
      const wantedName = options.nameProject
        ? modelFileStem(options.nameFrom ?? inputs[0]?.file.name ?? "") || before.projectName
        : before.projectName;
      useApp.setState({ projectName: wantedName });
    }
    candidate = null;
    added = true;
  } catch (error) {
    if (isCurrent()) useApp.setState({ loadError: errorText(error) });
  } finally {
    if (snapshotTaken && !added) await discardSnapshot();
    if (discardHandles) await Promise.all(handles.map(({ handleId }) => slicer.discardModelFile(handleId)));
    if (candidate) {
      if (stateSet && isCurrent()) {
        useApp.setState({
          plater: before.plater,
          scene: before.scene,
          sessionSettings: before.sessionSettings,
          file: before.file,
          currentPlate: before.currentPlate,
        });
      }
      void candidate.free();
    }
    if (isCurrent()) useApp.setState({ loadingFile: false });
  }
  return added;
}

/** A single STEP add with explicit options; kept for callers outside the dispatcher. */
export async function addStepGeometryFile(
  file: File | { name: string; bytes: Uint8Array },
  options: CadImportOptions,
  snapshot?: string,
) {
  const bytes = file instanceof File ? new Uint8Array(await file.arrayBuffer()) : file.bytes;
  const { plater, scene, currentPlate } = useApp.getState();
  if (!plater || !scene) {
    await importStepFile({ name: file.name, bytes }, options);
    return;
  }
  const previous = new Set(scene.objects.map(({ id }) => id));
  await addGeometryBatch(
    [{ file: { name: file.name, bytes }, kind: "step", options }],
    false,
    true,
    snapshot ?? null,
    plater,
    previous,
    currentPlate,
    { nameProject: false },
  );
}

/** Engine recovery reloads the kept batch with its stored per-file and multi-file answers. */
export async function recoverModelBatch(
  files: File[],
  decisions: (ModelFileDecisions | undefined)[],
  stepOptions: (CadImportOptions | undefined)[] | undefined,
  choices: { asMultipart: boolean; autoDrop: boolean },
) {
  const state = useApp.getState();
  const previous = state.scene ? new Set(state.scene.objects.map(({ id }) => id)) : null;
  await addGeometryBatch(
    files.map((file) => ({ file, kind: isStepFile(file.name) ? ("step" as const) : ("model" as const) })),
    choices.asMultipart,
    choices.autoDrop,
    null,
    state.plater,
    previous,
    state.currentPlate,
    { nameProject: true, nameFrom: files[0]?.name ?? "" },
    false,
    { decisions, stepOptions, multi: { yes: choices.asMultipart, autoDrop: choices.autoDrop } },
  );
}
