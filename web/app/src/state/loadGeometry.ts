import type { CadImportOptions, ModelFileDecisions, ModelFileInfo, PlaterLayout } from "@ares-slicer/wasm";
import { openStepImport } from "./importSession";
import { answerTooLarge, askFileDecisions, askMultiFileQuestion } from "./modelFileQuestions";
import { modelFileStem, unnamedProject } from "./modelFiles";
import { importStepFile, savedStepImportOptions } from "./stepImport";
import { applyRefreshed } from "./platerOps";
import { currentThreeMfRequest, GEOMETRY_PRESETS_REQUIRED } from "./threeMfImport";
import { slicer } from "./slicer";
import { useApp } from "./store";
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
  mergeAllExisting?: boolean;
  existingObjects?: number;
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

export async function addGeometryBatch(
  inputs: readonly GeometryInput[],
  mergeFiles: boolean,
  autoDrop: boolean,
  snapshot: string | null,
  plater: NonNullable<ReturnType<typeof useApp.getState>["plater"]>,
  previous: ReadonlySet<number>,
  currentPlate: number,
  options: LoadOptions,
  askMulti = false,
) {
  const job = ++loadJobs.current;
  const snapshotTaken = snapshot !== null;
  let added = false;
  if (snapshotTaken) takeSnapshot(snapshot);
  useApp.setState({ loadingFile: true, loadError: undefined, loadWarning: undefined, saveError: undefined });
  const handles: { handleId: number; decisions: ModelFileDecisions }[] = [];
  let discardHandles = true;
  let colorsDropped = false;
  let lastError: string | null = null;
  let objectCount = options.existingObjects ?? 0;
  try {
    for (const input of inputs) {
      let resolved = input;
      if (resolved.kind === "step" && !resolved.options) {
        const chosen = await openStepImport(resolved.file as File);
        if (!chosen) continue;
        resolved = { ...resolved, options: chosen };
      }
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
      if (job !== loadJobs.current) return;
      const decisions = await askFileDecisions(resolved.file.name, info);
      handles[handles.length - 1].decisions = decisions;
      objectCount += decisions.mergeMultipart ? 1 : Math.max(info.objectNames.length, 1);
    }
    if (!handles.length) {
      if (lastError) useApp.setState({ loadError: lastError });
      return;
    }
    let merged = mergeFiles;
    let auto = autoDrop;
    let mergeAll = false;
    if (askMulti && objectCount > 1) {
      const answer = await askMultiFileQuestion();
      merged = answer?.yes === true;
      auto = answer?.autoDrop ?? true;
      if (merged && options.mergeAllExisting) {
        merged = false;
        mergeAll = true;
      }
    }
    let layout: PlaterLayout | null = null;
    if (handles.length > 1 && inputs.some(({ kind }) => kind === "threeMf")) {
      for (const handle of handles) {
        const prepared = await plater.prepareGeometryFiles([handle], false, true);
        layout = await plater.addGeometryFiles(prepared, await answerTooLarge(prepared.questions));
      }
      discardHandles = false;
    } else {
      const prepared = await plater.prepareGeometryFiles(handles, merged, auto);
      discardHandles = false;
      try {
        layout = await plater.addGeometryFiles(prepared, await answerTooLarge(prepared.questions));
      } catch (error) {
        await plater.discardGeometryFiles(prepared);
        throw error;
      }
    }
    if (!layout || useApp.getState().plater !== plater) return;
    let refreshed = await applyRefreshed(plater, layout, currentPlate);
    if (!refreshed) return;
    if (mergeAll) {
      const mergedLayout = await plater.assemble(
        refreshed.objects.map((_, index) => index),
        [],
      );
      refreshed = await applyRefreshed(plater, mergedLayout, currentPlate);
      if (!refreshed) return;
    }
    const created = refreshed.objects.filter(({ id }) => !previous.has(id));
    const current = useApp.getState();
    useApp.setState({
      selectedObject: created[0]?.id ?? null,
      selectedInstance: null,
      filamentSelection: created.map(({ id }) => ({ object: id })),
      loadWarning: colorsDropped ? "The colours were left out of this model." : undefined,
      loadError: lastError ?? undefined,
      ...(options.nameProject && unnamedProject(current.projectName)
        ? { projectName: modelFileStem(options.nameFrom ?? "") || current.projectName }
        : {}),
    });
    added = true;
  } catch (error) {
    if (useApp.getState().plater === plater) useApp.setState({ loadError: errorText(error) });
  } finally {
    if (snapshotTaken && !added) await discardSnapshot();
    if (discardHandles) await Promise.all(handles.map(({ handleId }) => slicer.discardModelFile(handleId)));
    if (job === loadJobs.current) useApp.setState({ loadingFile: false });
  }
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
