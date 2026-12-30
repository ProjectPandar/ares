/**
 * `Plater::load_files`, `Plater::add_file` and `Plater::open_3mf_file`
 * (`Plater.cpp:8980-10510, 16692-16755, 18815-19190`): one file dispatcher for
 * open, import, Add Models and drops, with the five LoadFilesType branches and
 * the geometry add path (`load_model_objects` via prepare/addGeometryFiles).
 */
import { importFile } from "./actions";
import { openStepImport } from "./importSession";
import { isStepFile, isThreeMfFile, modelFileStem, unnamedProject } from "./modelFiles";
import { addGeometryBatch, errorText, loadJobs, type GeometryInput, type LoadOptions } from "./loadGeometry";
import { importModelFile } from "./modelImport";
import { importStepFile, savedStepImportOptions } from "./stepImport";
import { currentPreferences, threeMfLoadAction } from "./preferenceActions";
import { withUnsavedProjectConfirm } from "./projectClose";
import { useApp } from "./store";
import type { PathFile } from "./scadImport";

export { addStepGeometryFile } from "./loadGeometry";

export type LoadOrigin = "openProject" | "import" | "drop";

const LOAD_GEOMETRY_ONLY = 4;
const OPEN_AS_PROJECT = 30;
const SUPPORTED = /\.(3mf|stl|oltp|obj|amf|drc|step|stp|scad|zip)$/i;
const encoder = new TextEncoder();

let pendingImport: { file: File; resolve: (strategy: number | null) => void } | null = null;

function compareBytes(left: File, right: File) {
  const a = encoder.encode(left.name);
  const b = encoder.encode(right.name);
  for (let index = 0; index < Math.min(a.length, b.length); index += 1) {
    if (a[index] !== b[index]) return a[index] - b[index];
  }
  return a.length - b.length;
}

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
  const { plater, scene, currentPlate, projectName } = useApp.getState();
  if (!plater || !scene) {
    await importFile(file, strategy);
    if (unnamedProject(projectName)) useApp.setState({ projectName });
    return;
  }
  const previous = new Set(scene.objects.map(({ id }) => id));
  await addGeometryBatch([{ file, kind: "threeMf" }], false, true, "Import Object", plater, previous, currentPlate, {
    nameProject: false,
  });
}

async function addThreeMfGeometryFile(file: File) {
  const { plater, scene, currentPlate, projectName } = useApp.getState();
  if (!plater || !scene) {
    await importFile(file, LOAD_GEOMETRY_ONLY);
    if (unnamedProject(projectName)) useApp.setState({ projectName });
    return;
  }
  const previous = new Set(scene.objects.map(({ id }) => id));
  await addGeometryBatch([{ file, kind: "threeMf" }], false, true, null, plater, previous, currentPlate, {
    nameProject: false,
  });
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
  if (!items.some(({ path }) => /\.(scad|zip)$/i.test(path))) {
    await dispatchFiles(
      items.map(({ file }) => file),
      origin,
    );
    return;
  }
  const job = ++loadJobs.current;
  useApp.setState({ loadingFile: true, loadError: undefined, loadWarning: undefined, saveError: undefined });
  try {
    const { resolveScadProjectInputs } = await import("./scadImport");
    const files = await resolveScadProjectInputs(items);
    if (job !== loadJobs.current) return;
    useApp.setState({ loadingFile: false });
    await dispatchFiles(files, origin);
  } catch (error) {
    if (job === loadJobs.current) useApp.setState({ loadingFile: false, loadError: errorText(error) });
  }
}

function modelType(files: readonly File[]) {
  const three = files.filter((file) => isThreeMfFile(file.name)).length;
  if (files.length === 1) return three === 1 ? "Single3MF" : "SingleOther";
  if (three === files.length) return "Multiple3MF";
  if (three === 0) return "MultipleOther";
  return "Multiple3MFOther";
}

async function dispatchFiles(files: File[], origin: LoadOrigin) {
  if (!files.length) return;
  if (origin === "openProject") {
    openProjectFile(files[0]);
    return;
  }
  const supported = files.filter((file) => SUPPORTED.test(file.name));
  const candidates = supported.length ? supported : files.length === 1 ? files : [];
  if (!candidates.length) return;
  const labelNames = (supported.length ? supported : candidates).map(({ name }) => name);
  if (origin === "drop") candidates.sort(compareBytes);
  const kind = modelType(candidates);
  const addLabel = origin === "drop" ? (candidates.length === 1 ? "Load File: " : "Load Files: ") : "Import Objects: ";
  const snapshot = `${addLabel}${labelNames.join(", ")}`;
  const options: LoadOptions = { nameProject: origin === "import" };
  if (kind === "Single3MF") {
    await openThreeMf(candidates[0], true);
    return;
  }
  if (kind === "Multiple3MF") {
    await openThreeMf(candidates[0], true);
    for (const file of candidates.slice(1)) await addThreeMfGeometryFile(file);
    return;
  }
  if (kind === "Multiple3MFOther") {
    const first = candidates.find((file) => isThreeMfFile(file.name))!;
    const rest = candidates.filter((file) => file !== first);
    const three = rest.filter((file) => isThreeMfFile(file.name));
    const other = rest.filter((file) => !isThreeMfFile(file.name));
    await openThreeMf(first, true);
    for (const file of three) await addThreeMfGeometryFile(file);
    if (other.length) await addOtherFiles(other, null, false, { ...options, nameFrom: other[0].name });
    return;
  }
  await addOtherFiles(candidates, snapshot, kind === "MultipleOther", { ...options, nameFrom: candidates[0].name });
}

function otherInputs(files: readonly File[]): GeometryInput[] {
  const askStep = currentPreferences().enableStepMeshSetting;
  return files.map((file) =>
    isStepFile(file.name)
      ? { file, kind: "step" as const, options: askStep ? undefined : savedStepImportOptions() }
      : { file, kind: "model" as const },
  );
}

async function addOtherFiles(files: File[], snapshot: string | null, askMulti: boolean, options: LoadOptions) {
  if (!files.length) return;
  const state = useApp.getState();
  if (!state.plater || !state.scene) {
    await importOtherIntoEmpty(files, snapshot, askMulti, options);
    return;
  }
  const previous = new Set(state.scene.objects.map(({ id }) => id));
  await addGeometryBatch(
    otherInputs(files),
    false,
    true,
    snapshot,
    state.plater,
    previous,
    state.currentPlate,
    options,
    askMulti,
  );
}

/** Empty project: the first file creates the session, the rest add to it with the same questions. */
async function importOtherIntoEmpty(files: File[], snapshot: string | null, askMulti: boolean, options: LoadOptions) {
  const beforeName = useApp.getState().projectName;
  const finishName = (first: File, loaded: boolean) => {
    if (!loaded) return;
    if (options.nameProject) {
      if (unnamedProject(beforeName)) useApp.setState({ projectName: modelFileStem(options.nameFrom ?? first.name) });
    } else if (unnamedProject(beforeName)) {
      useApp.setState({ projectName: beforeName });
    }
  };
  if (files.length === 1) {
    const file = files[0];
    if (isThreeMfFile(file.name)) {
      await openThreeMf(file, true);
      return;
    }
    let loaded = false;
    try {
      if (isStepFile(file.name)) {
        const opts = currentPreferences().enableStepMeshSetting ? await openStepImport(file) : savedStepImportOptions();
        if (opts) {
          const bytes = new Uint8Array(await file.arrayBuffer());
          await importStepFile({ name: file.name, bytes }, opts);
          loaded = Boolean(useApp.getState().plater);
        }
      } else {
        await importModelFile(file);
        loaded = Boolean(useApp.getState().plater);
      }
    } catch (error) {
      useApp.setState({ loadError: errorText(error) });
    }
    finishName(file, loaded);
    return;
  }
  let start = 0;
  let loaded = false;
  for (; start < files.length && !loaded; start += 1) {
    const file = files[start];
    try {
      if (isStepFile(file.name)) {
        const opts = currentPreferences().enableStepMeshSetting ? await openStepImport(file) : savedStepImportOptions();
        if (!opts) continue;
        const bytes = new Uint8Array(await file.arrayBuffer());
        await importStepFile({ name: file.name, bytes }, opts);
      } else {
        await importModelFile(file);
      }
      loaded = Boolean(useApp.getState().plater && useApp.getState().scene);
    } catch (error) {
      useApp.setState({ loadError: errorText(error) });
    }
  }
  if (!loaded) return;
  finishName(files[start - 1], true);
  const rest = files.slice(start);
  if (!rest.length) return;
  const state = useApp.getState();
  const previous = new Set(state.scene!.objects.map(({ id }) => id));
  await addGeometryBatch(
    otherInputs(rest),
    false,
    true,
    snapshot,
    state.plater!,
    previous,
    state.currentPlate,
    askMulti ? { ...options, mergeAllExisting: true, existingObjects: previous.size } : options,
    askMulti,
  );
}
