import { download } from "./actions";
import { presetCatalog } from "./presetCatalog";
import { filamentPresetEdits, overrideTokens, profileSliceRequest } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { presetSliceBlocker } from "./presets";
import { modelFileStem } from "./modelFiles";
import { stlSessionOpened } from "./stlSession";
import { captureExportPlatePictures } from "../viewport/plateCapture";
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
  if (!file || !scene || !scene.objects.length) return "Open or import a model to save a project.";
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
  const { file, scene, overrides, processDraft, plater, presetSelection } = state;
  if (file !== selectedFile || saveProjectBlocker(state)) return;
  const stillOpen = () =>
    useApp.getState().file === file && useApp.getState().plater === plater && opening === stlSessionOpened();
  const pictures = await captureExportPlatePictures("project");
  if (!stillOpen()) return;
  let bytes: Uint8Array<ArrayBuffer>;
  if (presetSelection) {
    const { profiles, request } = await profileSliceRequest(scene!, presetSelection, processDraft);
    if (!stillOpen()) return;
    bytes = await plater!.saveProjectWithProfiles(await presetCatalog(), profiles, request, pictures);
  } else {
    const { filamentDrafts } = state;
    const tokens = await overrideTokens(overrides);
    const preset_edits = await filamentPresetEdits(filamentDrafts);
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
  const stem = modelFileStem(file!.name).replace(/[/\\\0]/g, "_");
  return { bytes, stem: stem || "Untitled" };
}

/** Browser equivalent of Plater::save_project: both menu commands download the current scene. */
export async function saveProject() {
  const file = useApp.getState().file;
  useApp.setState({ saveError: undefined });
  try {
    const project = await projectBytes();
    if (project) download(project.bytes, `${project.stem}.3mf`, "model/3mf");
  } catch (error) {
    if (useApp.getState().file === file) useApp.setState({ saveError: (error as Error).message });
  }
}
