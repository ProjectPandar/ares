import { download } from "./actions";
import { projectStem } from "./fileNames";
import { filamentPicksCommitted } from "./filamentQueue";
import { documentArguments } from "./presetSlice";
import { presetSliceBlocker } from "./presets";
import { stlSessionOpened } from "./stlSession";
import { captureExportPlatePictures } from "../viewport/plateCapture";
import { markProjectSaved } from "./projectDirty";
import { backupOwner } from "./autoBackup";
import { clearBackup } from "./backupStore";
import { addRecentProject, recentError } from "./recentFiles";
import { useApp } from "./store";

export function saveProjectBlocker({
  file,
  scene,
  presetSelection,
  plater,
  loadingFile,
  printerSelectionPending,
  arranging,
  slice,
}: ReturnType<typeof useApp.getState>) {
  if (loadingFile || printerSelectionPending || arranging || slice.status === "slicing")
    return "Wait for the current plater operation to finish.";
  if (!file || !scene) return "Open or import a model to save a project.";
  if (
    scene.format !== "3mf" &&
    (file.kind === "single" || file.kind === "model") &&
    (!presetSelection || presetSliceBlocker(presetSelection, scene))
  ) {
    return "Select a printer, process, and filament before saving this STL as a project.";
  }
  if (!plater) return "Wait for the project to finish opening.";
  return undefined;
}

/**
 * The current scene as saved-project bytes (Plater::save_project) and the project file stem, or
 * undefined when the project changed meanwhile.
 */
export async function projectBytes(): Promise<{ bytes: Uint8Array<ArrayBuffer>; stem: string } | undefined> {
  const opening = stlSessionOpened();
  const selectedFile = useApp.getState().file;
  await opening;
  const state = useApp.getState();
  const { file, plater } = state;
  if (file !== selectedFile || saveProjectBlocker(state)) return;
  const stillOpen = () =>
    useApp.getState().file === file && useApp.getState().plater === plater && opening === stlSessionOpened();
  const pictures = await captureExportPlatePictures("project");
  // Upstream's filament events have ended before Save runs.
  await filamentPicksCommitted();
  if (!stillOpen()) return;
  const args = await documentArguments();
  if (!stillOpen()) return;
  const bytes =
    args.kind === "profiles"
      ? await plater!.saveProjectWithProfiles(args.catalog, args.profiles, args.request, pictures)
      : await plater!.saveProject(args.overrides, pictures);
  if (!stillOpen()) return undefined;
  return { bytes, stem: projectStem(file!.name, "Untitled") };
}

async function saveProjectNamed(name?: string) {
  const file = useApp.getState().file;
  useApp.setState({ saveError: undefined });
  try {
    const project = await projectBytes();
    if (!project) return false;
    const stem = projectStem(name ?? useApp.getState().projectName, "Untitled");
    download(project.bytes, `${stem}.3mf`, "model/3mf");
    useApp.setState({ projectFile: stem, ...(name !== undefined ? { projectName: stem } : {}) });
    markProjectSaved();
    await clearBackup(backupOwner);
    void addRecentProject(`${stem}.3mf`, project.bytes).catch(recentError);
    return true;
  } catch (error) {
    if (useApp.getState().file === file) useApp.setState({ saveError: (error as Error).message });
    return false;
  }
}

/** Save Project as… asks for the name first (`Plater::save_project(true)`). */
export function promptSaveProjectAs(): Promise<boolean> {
  return new Promise((resolve) => {
    if (useApp.getState().saveAsPrompt) {
      resolve(false);
      return;
    }
    useApp.setState({
      saveAsPrompt: (name) => {
        useApp.setState({ saveAsPrompt: null });
        if (name === null) resolve(false);
        else void saveProjectAs(name).then(resolve);
      },
    });
  });
}

/** `Plater::save_project(false)`: without a project file name it behaves as Save As. */
export async function saveProject() {
  if (!useApp.getState().projectFile) return promptSaveProjectAs();
  return saveProjectNamed();
}

/** `Plater::save_project(true)`: the chosen name becomes the project name. */
export async function saveProjectAs(name: string) {
  return saveProjectNamed(name);
}
