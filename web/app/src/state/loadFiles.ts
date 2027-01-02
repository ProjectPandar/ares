/**
 * `Plater::load_files`, `Plater::add_file` and `Plater::open_3mf_file`
 * (`Plater.cpp:8980-10510, 16692-16755, 18815-19190`): one file dispatcher for
 * open, import, Add Models and drops, with the five LoadFilesType branches and
 * the geometry add path (`load_model_objects` via prepare/addGeometryFiles).
 */
import { importFile } from "./actions";
import { addRecentModelFiles, recentError } from "./recentFiles";
import { isStepFile, isThreeMfFile, unnamedProject } from "./modelFiles";
import { addGeometryBatch, errorText, loadJobs, type GeometryInput, type LoadOptions } from "./loadGeometry";
import type { TextureImportResource } from "@ares-slicer/wasm";
import { savedStepImportOptions } from "./stepImport";
import { currentPreferences, threeMfLoadAction } from "./preferenceActions";
import { withUnsavedProjectConfirm } from "./projectClose";
import { slicer } from "./slicer";
import { useApp } from "./store";
import type { PathFile } from "./scadImport";
import { askArchiveEntries, extractArchiveEntries, hasScadEntry } from "./zipArchive";

export { addStepGeometryFile } from "./loadGeometry";

export type LoadOrigin = "openProject" | "import" | "drop";

/** The undo step of one load (`Plater::TakeSnapshot`): the first part that adds something takes `label`. */
interface UndoStep {
  label: string | null;
}

const LOAD_GEOMETRY_ONLY = 4;
const OPEN_AS_PROJECT = 30;
const SUPPORTED = /\.(3mf|stl|oltp|obj|glb|amf|drc|step|stp|scad|zip)$/i;
const encoder = new TextEncoder();
const isZip = (path: string) => /\.zip$/i.test(path);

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
export async function openThreeMf(
  file: File,
  importing: boolean,
  step: UndoStep = { label: "Import Object" },
): Promise<void> {
  const action = threeMfLoadAction(importing);
  if (action === "ask") {
    useApp.setState({ loadingFile: false, pendingImportFile: file });
    const choice = await new Promise<number | null>((resolve) => {
      pendingImport = { file, resolve };
    });
    if (choice !== null) await applyThreeMfStrategy(file, choice, step);
    return;
  }
  await applyThreeMfStrategy(file, action === "geometry" ? LOAD_GEOMETRY_ONLY : OPEN_AS_PROJECT, step);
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

async function applyThreeMfStrategy(file: File, strategy: number, step: UndoStep) {
  if (strategy === OPEN_AS_PROJECT) await withUnsavedProjectConfirm(() => importFile(file, OPEN_AS_PROJECT));
  else await addThreeMfGeometryFile(file, step);
}

async function addThreeMfGeometryFile(file: File, step: UndoStep) {
  const { plater, scene, currentPlate, projectName } = useApp.getState();
  if (!plater || !scene) {
    await importFile(file, LOAD_GEOMETRY_ONLY);
    if (unnamedProject(projectName)) useApp.setState({ projectName });
    return;
  }
  const previous = new Set(scene.objects.map(({ id }) => id));
  const added = await addGeometryBatch(
    [{ file, kind: "threeMf" }],
    false,
    true,
    step.label,
    plater,
    previous,
    currentPlate,
    { nameProject: false },
  );
  if (added) step.label = null;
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

/** The input wrapper with lazy OpenSCAD ZIP/folder resolution and the ZIP archive dialog. */
export async function importPathFiles(items: readonly PathFile[], origin: "import" | "drop" = "import") {
  if (!items.length) return;
  const zipPath = (item: PathFile) => item.path || item.file.name;
  const zips = items.filter((item) => isZip(zipPath(item)));
  const others = items.filter((item) => !isZip(zipPath(item)));
  if (!zips.length) {
    if (!others.some(({ path }) => /\.scad$/i.test(path))) {
      await dispatchFiles(
        items.map(({ file }) => file),
        origin,
      );
      return;
    }
    await resolveScadAndDispatch(items, origin);
    return;
  }
  if (others.some(({ path }) => /\.scad$/i.test(path))) {
    await resolveScadAndDispatch(items, origin);
    return;
  }
  await importZipFiles(
    items.map(({ file }) => file),
    origin,
  );
}

const loadLabel = (files: readonly File[]) =>
  `${files.length === 1 ? "Load File: " : "Load Files: "}${files.map(({ name }) => name).join(", ")}`;

/** `Plater::load_files(wxArrayString)` with ZIP archives among the files (`Plater.cpp:18806-18973`). */
export async function importZipFiles(chosen: readonly File[], origin: "import" | "drop") {
  const files = chosen.filter(({ name }) => SUPPORTED.test(name));
  const step: UndoStep = { label: loadLabel(files) };
  files.sort(compareBytes);
  const [project, ...projects] = files.filter(({ name }) => isThreeMfFile(name));
  if (project) await openThreeMf(project, true);
  for (const file of projects) await addThreeMfGeometryFile(file, step);
  for (const file of files) if (isZip(file.name)) await importZipFile(file, origin, step);
  const models = files.filter(({ name }) => !isThreeMfFile(name) && !isZip(name));
  if (models.length)
    await addOtherFiles(
      models,
      step,
      !project,
      {
        nameProject: !project && origin === "import",
        nameFrom: models[0].name,
      },
      files,
    );
}

async function resolveScadAndDispatch(items: readonly PathFile[], origin: "import" | "drop") {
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

/** `Plater::preview_zip_archive` (`Plater.cpp:18482-18647`): list in the worker, choose, then load the chosen entries. */
async function importZipFile(file: File, origin: "import" | "drop", step: UndoStep) {
  let opened: { archiveId: number; entries: Awaited<ReturnType<typeof slicer.openZipArchive>>["entries"] };
  try {
    opened = await slicer.openZipArchive(new Uint8Array(await file.arrayBuffer()));
  } catch {
    useApp.setState({ loadError: `Loading of a ZIP archive on path ${file.name} has failed.` });
    return;
  }
  const { archiveId, entries } = opened;
  let closed = false;
  try {
    if (hasScadEntry(entries)) {
      await slicer.closeZipArchive(archiveId);
      closed = true;
      const { resolveScadProjectInputs } = await import("./scadImport");
      const files = await resolveScadProjectInputs([{ path: file.name, file }]);
      await dispatchFiles(files, origin);
      return;
    }
    const selected = await askArchiveEntries(file.name, entries);
    if (!selected?.length) return;
    const { files, errors } = await extractArchiveEntries(archiveId, selected);
    await loadArchiveFiles(files, step);
    if (errors.length) {
      const current = useApp.getState().loadError;
      useApp.setState({ loadError: current ? `${current}\n${errors.join("\n")}` : errors.join("\n") });
    }
  } catch (error) {
    useApp.setState({ loadError: errorText(error) });
  } finally {
    if (!closed) await slicer.closeZipArchive(archiveId).catch(() => undefined);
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
    for (const file of candidates.slice(1)) await addThreeMfGeometryFile(file, { label: null });
    return;
  }
  if (kind === "Multiple3MFOther") {
    const first = candidates.find((file) => isThreeMfFile(file.name))!;
    const rest = candidates.filter((file) => file !== first);
    const three = rest.filter((file) => isThreeMfFile(file.name));
    const other = rest.filter((file) => !isThreeMfFile(file.name));
    await openThreeMf(first, true);
    for (const file of three) await addThreeMfGeometryFile(file, { label: null });
    await addOtherFiles(other, { label: null }, false, { nameProject: false }, files);
    return;
  }
  await addOtherFiles(
    candidates,
    { label: snapshot },
    kind === "MultipleOther",
    {
      ...options,
      nameFrom: candidates[0].name,
    },
    files,
  );
}

/** The chosen entries of an archive (`Plater.cpp:18595-18625`): one 3MF as if dropped, several as geometry. */
async function loadArchiveFiles(files: readonly File[], step: UndoStep) {
  const projects = files.filter((file) => isThreeMfFile(file.name));
  if (projects.length === 1) await openThreeMf(projects[0], true, step);
  else for (const project of projects) await addThreeMfGeometryFile(project, step);
  await addOtherFiles(
    files.filter((file) => !isThreeMfFile(file.name)),
    step,
    false,
    { nameProject: false },
  );
}

// OpenCV `cv::imdecode` (libslic3r/TexturePainting.cpp:44) accepts these picture types;
// core decodes PNG/JPEG and reports the original warning for the rest.
const TEXTURE_RESOURCE = /\.(mtl|png|jpe?g|bmp|tiff?|webp)$/i;

async function readTextureResources(allFiles: readonly File[]): Promise<TextureImportResource[]> {
  const unique = new Map<string, File>();
  for (const file of allFiles) {
    if (TEXTURE_RESOURCE.test(file.name)) unique.set(file.webkitRelativePath || file.name, file);
  }
  return Promise.all(
    [...unique].map(async ([name, file]) => [name, new Uint8Array(await file.arrayBuffer())] as const),
  );
}

async function otherInputs(files: readonly File[], allFiles: readonly File[]): Promise<GeometryInput[]> {
  const askStep = currentPreferences().enableStepMeshSetting;
  const resources = await readTextureResources(allFiles);
  return files.map((file) => {
    if (isStepFile(file.name)) {
      return { file, kind: "step" as const, options: askStep ? undefined : savedStepImportOptions() };
    }
    if (/\.obj$/i.test(file.name)) return { file, kind: "model" as const, resources };
    return { file, kind: "model" as const };
  });
}

async function addOtherFiles(
  files: readonly File[],
  step: UndoStep,
  askMulti: boolean,
  options: LoadOptions,
  allFiles: readonly File[] = files,
) {
  if (!files.length) return;
  const state = useApp.getState();
  const previous = state.scene ? new Set(state.scene.objects.map(({ id }) => id)) : null;
  const added = await addGeometryBatch(
    await otherInputs(files, allFiles),
    false,
    true,
    step.label,
    state.plater,
    previous,
    state.currentPlate,
    options,
    askMulti,
  );
  if (added) {
    step.label = null;
    if (currentPreferences().recentModels) void addRecentModelFiles(files).catch(recentError);
  }
}
