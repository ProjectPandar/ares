/**
 * `Plater::load_files`, `Plater::add_file` and `Plater::open_3mf_file`
 * (`Plater.cpp:8980-10510, 16692-16755, 18815-19190`): one file dispatcher for
 * open, import, Add Models and drops, with the five LoadFilesType branches and
 * the geometry add path (`load_model_objects` via prepare/addGeometryFiles).
 */
import { importFile } from "./actions";
import { isStepFile, isThreeMfFile, unnamedProject } from "./modelFiles";
import { addGeometryBatch, errorText, loadJobs, type GeometryInput, type LoadOptions } from "./loadGeometry";
import { savedStepImportOptions } from "./stepImport";
import { currentPreferences, threeMfLoadAction } from "./preferenceActions";
import { withUnsavedProjectConfirm } from "./projectClose";
import { slicer } from "./slicer";
import { useApp } from "./store";
import type { PathFile } from "./scadImport";
import { askArchiveEntries, extractArchiveEntries, hasScadEntry } from "./zipArchive";
import { takeSnapshot } from "./undoRedo";

export { addStepGeometryFile } from "./loadGeometry";

export type LoadOrigin = "openProject" | "import" | "drop" | "archive";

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

async function addThreeMfGeometryFile(file: File, snapshot: string | null = null) {
  const { plater, scene, currentPlate, projectName } = useApp.getState();
  if (!plater || !scene) {
    await importFile(file, LOAD_GEOMETRY_ONLY);
    if (unnamedProject(projectName)) useApp.setState({ projectName });
    return;
  }
  const previous = new Set(scene.objects.map(({ id }) => id));
  await addGeometryBatch([{ file, kind: "threeMf" }], false, true, snapshot, plater, previous, currentPlate, {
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

/** The input wrapper with lazy OpenSCAD ZIP/folder resolution and the ZIP archive dialog. */
export async function importPathFiles(items: readonly PathFile[], origin: "import" | "drop" = "import") {
  if (!items.length) return;
  const isZip = (path: string) => /\.zip$/i.test(path);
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
  const label = (names: readonly string[]) =>
    names.length === 1 ? `Load File: ${names[0]}` : `Load Files: ${names.join(", ")}`;
  const chosen = items.map((item) => item.path.split("/").at(-1) || item.file.name);
  await importArchiveItems(zips, others, origin, label(chosen));
}

/** `load_files(wxArrayString)` (`Plater.cpp:18907-18973`): ZIPs first, then the remaining models in one load. */
async function importArchiveItems(
  zips: readonly PathFile[],
  others: readonly PathFile[],
  origin: "import" | "drop",
  label: string,
) {
  const three = others.filter((item) => isThreeMfFile(item.file.name));
  const models = others.filter((item) => !isThreeMfFile(item.file.name));
  const sortedZips = [...zips].sort((left, right) => compareBytes(left.file, right.file));
  let snapshotTaken = false;
  if (three.length) {
    await openThreeMf(three[0].file, true);
    for (const item of three.slice(1)) {
      await addThreeMfGeometryFile(item.file, snapshotTaken ? null : label);
      snapshotTaken = true;
    }
    for (const zip of sortedZips) {
      const taken = await importZipFile(zip.file, origin, snapshotTaken ? null : label);
      snapshotTaken ||= taken;
    }
    if (models.length) {
      await addOtherFiles(
        models.map((item) => item.file),
        snapshotTaken ? null : label,
        false,
        { nameProject: false },
      );
    }
    return;
  }
  for (const zip of sortedZips) {
    const taken = await importZipFile(zip.file, origin, snapshotTaken ? null : label);
    snapshotTaken ||= taken;
  }
  if (models.length) {
    const files = models.map((item) => item.file);
    await addOtherFiles(files, snapshotTaken ? null : label, models.length + sortedZips.length > 1, {
      nameProject: origin === "import",
      nameFrom: files[0]?.name,
    });
  }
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

/** `Plater::preview_zip_archive` (`Plater.cpp:18482-18647`): list in the worker, choose, then dispatch chosen entries. */
export async function importZipFiles(files: readonly File[], origin: "import" | "drop" = "import") {
  if (!files.length) return;
  const items = files.map((file) => ({ path: file.name, file }));
  const names = files.map((file) => file.name);
  const label = names.length === 1 ? `Load File: ${names[0]}` : `Load Files: ${names.join(", ")}`;
  await importArchiveItems(items, [], origin, label);
}

async function importZipFile(file: File, origin: "import" | "drop", label: string | null): Promise<boolean> {
  let opened: { archiveId: number; entries: Awaited<ReturnType<typeof slicer.openZipArchive>>["entries"] };
  try {
    opened = await slicer.openZipArchive(new Uint8Array(await file.arrayBuffer()));
  } catch {
    useApp.setState({ loadError: `Loading of a ZIP archive on path ${file.name} has failed.` });
    return false;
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
      return true;
    }
    const selected = await askArchiveEntries(file.name, entries);
    if (!selected?.length) return false;
    const { files, errors } = await extractArchiveEntries(archiveId, selected);
    let taken = false;
    if (files.length) taken = await dispatchArchiveFiles(files, label);
    if (errors.length) {
      const current = useApp.getState().loadError;
      useApp.setState({ loadError: current ? `${current}\n${errors.join("\n")}` : errors.join("\n") });
    }
    return taken;
  } catch (error) {
    useApp.setState({ loadError: errorText(error) });
    return false;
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
  if (origin === "archive") {
    const names = candidates.map(({ name }) => name);
    await dispatchArchiveFiles(
      candidates,
      names.length === 1 ? `Load File: ${names[0]}` : `Load Files: ${names.join(", ")}`,
    );
    return;
  }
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
    if (other.length) await addOtherFiles(other, null, false, { nameProject: false });
    return;
  }
  await addOtherFiles(candidates, snapshot, kind === "MultipleOther", { ...options, nameFrom: candidates[0].name });
}

/** Archive entries chosen in `FileArchiveDialog`: one 3MF opens through `openThreeMf`, all else adds geometry. */
async function dispatchArchiveFiles(files: File[], label: string | null): Promise<boolean> {
  const projects = files.filter((file) => isThreeMfFile(file.name));
  const models = files.filter((file) => !isThreeMfFile(file.name));
  if (projects.length === 1) {
    const strategy = await openThreeMf(projects[0], true);
    if (strategy === null) return false;
    if (label !== null) takeSnapshot(label);
    if (models.length) await addOtherFiles(models, null, false, { nameProject: false });
    return label !== null || models.length > 0;
  }
  let taken = false;
  for (const [index, project] of projects.entries()) {
    await addThreeMfGeometryFile(project, index === 0 ? label : null);
    taken ||= index === 0 && label !== null;
  }
  if (models.length) await addOtherFiles(models, projects.length ? null : label, false, { nameProject: false });
  return taken || (models.length > 0 && projects.length === 0 && label !== null);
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
  const previous = state.scene ? new Set(state.scene.objects.map(({ id }) => id)) : null;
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
