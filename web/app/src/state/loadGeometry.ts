import type {
  CadImportOptions,
  ModelFileDecisions,
  ModelFileInfo,
  PlaterLayout,
  PlaterSession,
  ProfileSliceOptions,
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
import type { TextureImportResource } from "@ares-slicer/wasm";
import {
  askTextureImports,
  loadTextureCandidates,
  type PendingTexture,
  type TextureCandidate,
} from "./textureImportLoad";
import { readBatchFiles, sceneFormat } from "./geometryBatch";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

type GeometryKind = "model" | "step" | "threeMf";
export const loadJobs = { current: 0 };

export type GeometryInput = {
  file: File | { name: string; bytes: Uint8Array };
  kind: GeometryKind;
  options?: CadImportOptions;
  resources?: readonly TextureImportResource[];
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
  const handles: { handleId: number; decisions: ModelFileDecisions; objectCount: number }[] = [];
  const openTextureHandles = new Set<number>();
  const textureCandidates: TextureCandidate[] = [];
  let pendingPaints = new Map<number, number>();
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
          useApp.setState({ loadingFile: true });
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
      if (!isCurrent()) return false;
      const decisions = recovery?.decisions[inputIndex] ?? (await askFileDecisions(resolved.file.name, info));
      savedDecisions[inputIndex] = decisions;
      const fileObjectCount = decisions.mergeMultipart ? 1 : Math.max(info.objectNames.length, 1);
      handles.push({ handleId, decisions, objectCount: fileObjectCount });
      objectCount += fileObjectCount;
      if (!recovery && resolved.kind === "model" && /\.(obj|glb)$/i.test(resolved.file.name)) {
        const bytes =
          resolved.file instanceof File ? new Uint8Array(await resolved.file.arrayBuffer()) : resolved.file.bytes;
        textureCandidates.push({
          inputIndex,
          handleId,
          filename: resolved.file.name,
          bytes,
          resources: resolved.resources ?? [],
        });
      }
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
        overrides: {},
      });
      stateSet = true;
      await seedNozzleCount();
      previous = new Set();
      currentPlate = 0;
      takeSnapshotIfNeeded();
    }
    const activePlater = plater;
    if (!activePlater) return false;
    const pendingTextures: PendingTexture[] = await loadTextureCandidates(textureCandidates, openTextureHandles);
    if (pendingTextures.length > 0) {
      const currentScene = await activePlater.scene();
      const slots = (currentScene.filamentSlots?.slots ?? []).map((slot) => ({
        preset: slot.preset,
        colour: slot.colour,
        isMixed: slot.isMixed,
      }));
      const asked = await askTextureImports(pendingTextures, openTextureHandles, slots, isCurrent);
      if (asked.cancelled) return false;
      pendingPaints = asked.pendingPaints;
      if (asked.removed.size > 0) {
        for (let index = handles.length - 1; index >= 0; index -= 1) {
          if (asked.removed.has(handles[index].handleId)) handles.splice(index, 1);
        }
        if (!handles.length) return false;
      }
      if (asked.suppressed.size > 0) colorsDropped = false;
    }
    takeSnapshotIfNeeded();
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
    let refreshed = await applyRefreshed(activePlater, layout, currentPlate);
    if (!refreshed) return false;
    if (pendingPaints.size > 0) {
      const createdBeforePaint = refreshed.objects.filter(({ id }) => !previous.has(id));
      let cursor = 0;
      for (const handle of handles) {
        const object = createdBeforePaint[cursor];
        cursor += handle.objectCount;
        const textureHandle = pendingPaints.get(handle.handleId);
        if (textureHandle === undefined || !object) continue;
        const applied = await activePlater.applyTexturedImport(object.id, textureHandle);
        openTextureHandles.delete(textureHandle);
        await slicer.textureImport.close(textureHandle);
        const nextScene = await applyRefreshed(activePlater, applied.layout, currentPlate);
        if (!nextScene) return false;
        refreshed = nextScene;
      }
    }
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
    if (openTextureHandles.size > 0) {
      await Promise.all([...openTextureHandles].map((handleId) => slicer.textureImport.close(handleId)));
    }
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
