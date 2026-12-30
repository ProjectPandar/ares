/**
 * `Plater::load_files`, `Plater::add_file` and `Plater::open_3mf_file`
 * (`Plater.cpp:8980-10510, 16692-16755, 18815-19045`): one file dispatcher for
 * open, import, Add Models and drops, with the five LoadFilesType branches and
 * the geometry add path (`load_model_objects` via prepare/addGeometryFiles).
 */
import type {
  CadImportOptions,
  GeometryQuestion,
  ModelFileDecisions,
  ModelFileInfo,
  PlaterLayout,
} from "@ares-slicer/wasm";
import { importFile } from "./actions";
import { openStepImport } from "./importSession";
import { askModelFileQuestion } from "./modelFilePrompt";
import { askModelFilePrompt } from "./modelPrompt";
import { isStepFile, isThreeMfFile, modelFileStem } from "./modelFiles";
import { openStepFile, savedStepImportOptions } from "./stepImport";
import { currentPreferences, threeMfLoadAction } from "./preferenceActions";
import { applyRefreshed } from "./platerOps";
import { presetCatalog } from "./presetCatalog";
import { withUnsavedProjectConfirm } from "./projectClose";
import { GEOMETRY_PRESETS_REQUIRED } from "./threeMfImport";
import { importModelFile } from "./modelImport";
import { importStlFiles } from "./stlImport";
import { overrideTokens } from "./presetSlice";
import { slicer } from "./slicer";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";
import type { PathFile } from "./scadImport";

export type LoadOrigin = "openProject" | "import" | "drop";
type GeometryKind = "model" | "step" | "threeMf";

const LOAD_GEOMETRY_ONLY = 4;
const OPEN_AS_PROJECT = 30;
const SUPPORTED = /\.(3mf|stl|oltp|obj|amf|drc|step|stp|scad|zip)$/i;
const LARGE_MESSAGE =
  "Your object appears to be too large, do you want to scale it down to fit the print bed automatically?";

let pendingImport: { file: File; resolve: (strategy: number | null) => void } | null = null;
let fileJobs = 0;

/** `determine_load_type` (`Plater.cpp:18977-19005`): asks, adds geometry or replaces the project. */
export async function openThreeMf(file: File, importing: boolean): Promise<number | null> {
  const action = threeMfLoadAction(importing);
  if (action === "ask") {
    useApp.setState({ loadingFile: false, pendingImportFile: file });
    const choice = await new Promise<number | null>((resolve) => {
      pendingImport = { file, resolve };
    });
    if (choice === null) return null;
    await applyThreeMfStrategy(file, choice);
    return choice;
  }
  const strategy = action === "geometry" ? LOAD_GEOMETRY_ONLY : OPEN_AS_PROJECT;
  await applyThreeMfStrategy(file, strategy);
  return strategy;
}

/** The ProjectDropDialog OK/Cancel result; Cancel leaves the project untouched. */
export function resolvePendingImport(strategy: number) {
  const pending = pendingImport;
  pendingImport = null;
  useApp.setState({ pendingImportFile: null });
  pending?.resolve(strategy);
}

export function cancelPendingImport() {
  const pending = pendingImport;
  pendingImport = null;
  useApp.setState({ pendingImportFile: null });
  pending?.resolve(null);
}

async function applyThreeMfStrategy(file: File, strategy: number) {
  if (strategy === OPEN_AS_PROJECT) {
    await withUnsavedProjectConfirm(() => importFile(file, OPEN_AS_PROJECT));
    return;
  }
  const { plater, scene, currentPlate } = useApp.getState();
  if (!plater || !scene) {
    await importFile(file, strategy);
    return;
  }
  const previous = new Set(scene.objects.map(({ id }) => id));
  await addGeometryBatch([{ file, kind: "threeMf" }], false, true, "Import Object", plater, previous, currentPlate);
}

export function openProjectFile(file: File) {
  if (isThreeMfFile(file.name)) void openThreeMf(file, false);
  else void dispatchFiles([file], "import");
}

/** One entry for File > Import, Add Models, the toolbar Add and drag and drop. */
export async function importFiles(files: File[], origin: "import" | "drop" = "import") {
  await importPathFiles(
    files.map((file) => ({ path: file.webkitRelativePath || file.name, file })),
    origin,
  );
}

/** Add Models (`GUI_Factories.cpp:1717-1719`) uses the same add_file dispatcher. */
export async function addModels(files: File[]) {
  await importFiles(files, "import");
}

/** The input wrapper with lazy OpenSCAD ZIP/folder resolution. */
export async function importPathFiles(items: readonly PathFile[], origin: "import" | "drop" = "import") {
  if (!items.length) return;
  const label = items.map(({ file }) => file.name);
  if (!items.some(({ path }) => /\.(scad|zip)$/i.test(path))) {
    await dispatchFiles(
      items.map(({ file }) => file),
      origin,
      label,
    );
    return;
  }
  const job = ++fileJobs;
  useApp.setState({ loadingFile: true, loadError: undefined, loadWarning: undefined, saveError: undefined });
  try {
    const { resolveScadProjectInputs } = await import("./scadImport");
    const files = await resolveScadProjectInputs(items);
    if (job !== fileJobs) return;
    useApp.setState({ loadingFile: false });
    await dispatchFiles(files, origin, label);
  } catch (error) {
    if (job === fileJobs) useApp.setState({ loadingFile: false, loadError: (error as Error).message });
  }
}

function modelType(files: readonly File[]) {
  const three = files.filter((file) => isThreeMfFile(file.name)).length;
  if (files.length === 1) return three === 1 ? "Single3MF" : "SingleOther";
  if (three === files.length) return "Multiple3MF";
  if (three === 0) return "MultipleOther";
  return "Multiple3MFOther";
}

async function dispatchFiles(files: File[], origin: LoadOrigin, labelNames = files.map(({ name }) => name)) {
  if (!files.length) return;
  if (origin === "openProject") {
    openProjectFile(files[0]);
    return;
  }
  const supported = files.filter((file) => SUPPORTED.test(file.name));
  const candidates = supported.length ? supported : files.length === 1 ? files : [];
  if (!candidates.length) return;
  if (origin === "drop") candidates.sort((left, right) => left.name.localeCompare(right.name));
  const kind = modelType(candidates);
  const addLabel = origin === "drop" ? (candidates.length === 1 ? "Load File: " : "Load Files: ") : "Import Objects: ";
  const snapshot = `${addLabel}${labelNames.join(", ")}`;
  if (kind === "Single3MF") {
    await openThreeMf(candidates[0], true);
    return;
  }
  if (kind === "Multiple3MF") {
    const first = await openThreeMf(candidates[0], true);
    if (first === null) return;
    for (const file of candidates.slice(1)) await addOtherFile(file, null);
    return;
  }
  if (kind === "Multiple3MFOther") {
    const first = candidates.find((file) => isThreeMfFile(file.name))!;
    const rest = candidates.filter((file) => file !== first);
    const chosen = await openThreeMf(first, true);
    if (chosen === null) return;
    const three = rest.filter((file) => isThreeMfFile(file.name));
    const other = rest.filter((file) => !isThreeMfFile(file.name));
    for (const file of [...three, ...other]) await addOtherFile(file, null);
    return;
  }
  await addOtherFiles(candidates, snapshot, kind === "MultipleOther");
}

async function addOtherFile(file: File, snapshot: string | null) {
  if (isStepFile(file.name)) {
    const options = savedStepImportOptions();
    if (currentPreferences().enableStepMeshSetting) {
      await openStepImport(file, true, snapshot ?? undefined);
      return;
    }
    await addStepGeometryFile(file, options, snapshot ?? undefined);
    return;
  }
  await addOtherFiles([file], snapshot, false);
}

/** A single STEP add, also used after StepMeshDialog confirms. */
export async function addStepGeometryFile(
  file: File | { name: string; bytes: Uint8Array },
  options: CadImportOptions,
  snapshot?: string,
) {
  const bytes = file instanceof File ? new Uint8Array(await file.arrayBuffer()) : file.bytes;
  const { plater, scene, currentPlate } = useApp.getState();
  if (!plater || !scene) {
    const { importStepFile } = await import("./stepImport");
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
  );
}

async function addOtherFiles(files: File[], snapshot: string | null, askMulti: boolean) {
  const state = useApp.getState();
  if (!state.plater || !state.scene) {
    await importIntoEmpty(files, askMulti);
    return;
  }
  if (files.length === 1 && isStepFile(files[0].name)) {
    await addOtherFile(files[0], snapshot);
    return;
  }
  const previous = new Set(state.scene.objects.map(({ id }) => id));
  await addGeometryBatch(
    files.map((file) => ({ file, kind: "model" })),
    false,
    true,
    snapshot,
    state.plater,
    previous,
    state.currentPlate,
    askMulti && files.length > 1,
  );
}

async function importIntoEmpty(files: File[], askMulti: boolean) {
  if (files.length === 1) {
    const file = files[0];
    if (isStepFile(file.name)) {
      if (currentPreferences().enableStepMeshSetting) await openStepImport(file, false);
      else openStepFile(file);
      return;
    }
    if (isThreeMfFile(file.name)) {
      await openThreeMf(file, true);
      return;
    }
    await importModelFile(file);
    return;
  }
  if (askMulti || files.length > 1) {
    const answer = await askModelFileQuestion(
      "An object with multiple parts was detected",
      "Load these files as a single object with multiple parts?",
      true,
    );
    if (!answer) return;
    await importStlFiles(files, { asMultipart: answer.yes, autoDrop: answer.autoDrop });
  }
}

type GeometryInput = {
  file: File | { name: string; bytes: Uint8Array };
  kind: GeometryKind;
  options?: CadImportOptions;
};

async function readGeometryHandle(input: GeometryInput): Promise<{ handleId: number; info: ModelFileInfo }> {
  const { kind, options } = input;
  const { name } = input.file;
  const bytes = input.file instanceof File ? new Uint8Array(await input.file.arrayBuffer()) : input.file.bytes;
  if (kind === "step") return slicer.readStepGeometry(bytes, name, options ?? savedStepImportOptions());
  if (kind === "model") return slicer.readModelFileGeometry(bytes, name);
  const state = useApp.getState();
  const selection = state.presetSelection;
  if (!selection?.process || !selection.filaments.length || !selection.filaments.every(Boolean))
    throw new Error(GEOMETRY_PRESETS_REQUIRED);
  const [catalog, overrides] = await Promise.all([presetCatalog(), overrideTokens(state.overrides)]);
  return slicer.readThreeMfGeometry(
    bytes,
    name,
    catalog,
    { machine: selection.printer, process: selection.process, filaments: selection.filaments },
    { seed: 0, overrides, placement: "none" },
  );
}

async function askFileDecisions(name: string, info: ModelFileInfo): Promise<ModelFileDecisions | null> {
  const decisions: ModelFileDecisions = { mergeMultipart: false };
  if (info.zeroVolumeRemoved > 0) {
    await askModelFilePrompt("zeroVolume", "Objects with zero volume removed", "The volume of the object is zero");
  }
  if (info.unitHint && !info.useInches) {
    const yes = await askModelFilePrompt(
      "unit",
      "Object too small",
      `The object from file ${name} is too small, and may be in meters or inches.\nDo you want to scale to millimeters?`,
    );
    if (yes) decisions.unitScale = info.unitHint;
  }
  if (info.multipart) {
    const yes = await askModelFilePrompt(
      "multipart",
      "Multi-part object detected",
      "This file contains several objects positioned at multiple heights.\nInstead of considering them as multiple objects, should the file be loaded as a single object with multiple parts?",
    );
    if (yes) decisions.mergeMultipart = true;
  }
  return decisions;
}

async function answerTooLarge(questions: readonly GeometryQuestion[]) {
  const answers: boolean[] = [];
  for (const question of questions) {
    if (question.scaleMesh) {
      await askModelFilePrompt("tooLargeMesh", "Object too large", LARGE_MESSAGE);
      answers.push(true);
    } else {
      answers.push(await askModelFilePrompt("tooLarge", "Object too large", LARGE_MESSAGE));
    }
  }
  return answers;
}

async function addGeometryBatch(
  inputs: readonly GeometryInput[],
  mergeFiles: boolean,
  autoDrop: boolean,
  snapshot: string | null,
  plater: NonNullable<ReturnType<typeof useApp.getState>["plater"]>,
  previous: ReadonlySet<number>,
  currentPlate: number,
  askMulti = false,
) {
  const job = ++fileJobs;
  const snapshotTaken = snapshot !== null;
  let added = false;
  if (snapshotTaken) takeSnapshot(snapshot);
  useApp.setState({ loadingFile: true, loadError: undefined, loadWarning: undefined, saveError: undefined });
  const handles: { handleId: number; decisions: ModelFileDecisions }[] = [];
  let discardHandles = true;
  let colorsDropped = false;
  try {
    let merged = mergeFiles;
    let auto = autoDrop;
    for (const input of inputs) {
      const { handleId, info } = await readGeometryHandle(input);
      colorsDropped ||= info.colorsDropped;
      handles.push({ handleId, decisions: { mergeMultipart: false } });
      if (job !== fileJobs) return;
      const decisions = await askFileDecisions(input.file.name, info);
      if (!decisions || job !== fileJobs) return;
      handles[handles.length - 1].decisions = decisions;
    }
    if (askMulti) {
      const answer = await askModelFileQuestion(
        "An object with multiple parts was detected",
        "Load these files as a single object with multiple parts?",
        true,
      );
      if (!answer) return;
      merged = answer.yes;
      auto = answer.autoDrop;
    }
    let layout: PlaterLayout | null = null;
    if (handles.length > 1 && inputs.some(({ kind }) => kind === "threeMf")) {
      for (const handle of handles) {
        const prepared = await plater.prepareGeometryFiles([handle], false, true);
        const answers = await answerTooLarge(prepared.questions);
        layout = await plater.addGeometryFiles(prepared, answers);
      }
      discardHandles = false;
    } else {
      const prepared = await plater.prepareGeometryFiles(handles, merged, auto);
      discardHandles = false;
      const answers = await answerTooLarge(prepared.questions);
      try {
        layout = await plater.addGeometryFiles(prepared, answers);
      } catch (error) {
        await plater.discardGeometryFiles(prepared);
        throw error;
      }
    }
    if (!layout || useApp.getState().plater !== plater) return;
    const refreshed = await applyRefreshed(plater, layout, currentPlate);
    if (!refreshed) return;
    const created = refreshed.objects.filter(({ id }) => !previous.has(id));
    const projectName = useApp.getState().projectName;
    useApp.setState({
      selectedObject: created[0]?.id ?? null,
      selectedInstance: null,
      filamentSelection: created.map(({ id }) => ({ object: id })),
      loadWarning: colorsDropped ? "The colours were left out of this model." : undefined,
      ...(projectName ? {} : { projectName: modelFileStem(inputs[0]?.file.name ?? "") || projectName }),
    });
    added = true;
  } catch (error) {
    if (useApp.getState().plater === plater)
      useApp.setState({
        loadError: (error as Error).message.replace(
          "3MF geometry import requires explicit current profile selection",
          GEOMETRY_PRESETS_REQUIRED,
        ),
      });
  } finally {
    if (snapshotTaken && !added) await discardSnapshot();
    if (discardHandles) await Promise.all(handles.map(({ handleId }) => slicer.discardModelFile(handleId)));
    if (job === fileJobs) useApp.setState({ loadingFile: false });
  }
}
