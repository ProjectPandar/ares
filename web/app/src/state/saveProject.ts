import { download } from "./actions";
import { projectStem } from "./fileNames";
import { filamentPicksCommitted } from "./filamentQueue";
import { presetCatalog } from "./presetCatalog";
import { overrideTokens, presetEdits, profileSliceRequest } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { presetSliceBlocker } from "./presets";
import { stlSessionOpened } from "./stlSession";
import { captureExportPlatePictures } from "../viewport/plateCapture";
import { previewOnlyBlocked } from "./previewOnly";
import { markProjectSaved } from "./projectDirty";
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
  previewOnly,
}: ReturnType<typeof useApp.getState>) {
  if (previewOnly) return "Unavailable in preview mode.";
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
  const { file, scene, plater } = state;
  if (file !== selectedFile || saveProjectBlocker(state)) return;
  const stillOpen = () =>
    useApp.getState().file === file && useApp.getState().plater === plater && opening === stlSessionOpened();
  const pictures = await captureExportPlatePictures("project");
  // Upstream's filament events have ended before Save runs.
  await filamentPicksCommitted();
  if (!stillOpen()) return;
  const { overrides, processDraft, presetSelection } = useApp.getState();
  let bytes: Uint8Array<ArrayBuffer>;
  if (presetSelection) {
    const { profiles, request } = await profileSliceRequest(scene!, presetSelection, processDraft);
    if (!stillOpen()) return;
    bytes = await plater!.saveProjectWithProfiles(await presetCatalog(), profiles, request, pictures);
  } else {
    const tokens = await overrideTokens(overrides);
    const preset_edits = await presetEdits();
    if (!stillOpen()) return;
    bytes =
      file!.kind === "stl-batch" || file!.kind === "step" || file!.kind === "model"
        ? await plater!.saveProject(tokens, pictures)
        : await plater!.saveProjectWithProfiles(
            await presetCatalog(),
            FROM_PROJECT,
            {
              seed: 0,
              placement: "none",
              overrides: tokens,
              ...(preset_edits.length ? { preset_edits } : {}),
            },
            pictures,
          );
  }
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
    void addRecentProject(`${stem}.3mf`, project.bytes).catch(recentError);
    return true;
  } catch (error) {
    if (useApp.getState().file === file) useApp.setState({ saveError: (error as Error).message });
    return false;
  }
}

/** Save Project as… asks for the name first (`Plater::save_project(true)`). */
export function promptSaveProjectAs(): Promise<boolean> {
  if (previewOnlyBlocked(useApp.getState())) return Promise.resolve(false);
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
  if (previewOnlyBlocked(useApp.getState())) return false;
  if (!useApp.getState().projectFile) return promptSaveProjectAs();
  return saveProjectNamed();
}

/** `Plater::save_project(true)`: the chosen name becomes the project name. */
export async function saveProjectAs(name: string) {
  if (previewOnlyBlocked(useApp.getState())) return false;
  return saveProjectNamed(name);
}
