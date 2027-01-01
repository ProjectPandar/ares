import type { Scene, WindowStlTarget } from "@ares-slicer/wasm";
import { filamentPicksCommitted } from "./filamentQueue";
import { download } from "./gcodeExport";
import { currentPreferences } from "./preferenceActions";
import { presetCatalog } from "./presetCatalog";
import { overrideTokens, profileSliceRequest } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { stlSessionOpened } from "./stlSession";
import { captureExportPlatePictures } from "../viewport/plateCapture";
import { sliceReadyForPrint } from "./sliceCheck";
import { useApp } from "./store";

export type StlSelectionKind = "none" | "single" | "multiple" | "refused";

/**
 * Window full-object selection classification for the object menu rows
 * (`Selection::update_type`, Selection.cpp:2317-2478): whole objects select
 * all instances; volume targets are never full; partial selections are
 * refused so the browser never downloads an empty STL.
 */
export function stlSelectionKind(
  scene: Scene | null,
  targets: readonly { object: number; volume?: number; instance?: number }[],
): StlSelectionKind {
  if (!scene || targets.length === 0) return "none";
  const chosen = new Map<number, Set<number>>();
  for (const target of targets) {
    if (target.volume !== undefined) return "refused";
    const object = scene.objects.find(({ id }) => id === target.object);
    if (!object) return "refused";
    const instances = chosen.get(object.id) ?? new Set<number>();
    if (target.instance === undefined) {
      for (let index = 0; index < object.instances.length; index += 1) instances.add(index);
    } else if (target.instance >= 0 && target.instance < object.instances.length) {
      instances.add(target.instance);
    } else {
      return "refused";
    }
    chosen.set(object.id, instances);
  }
  const full = [...chosen].every(([id, instances]) => {
    const object = scene.objects.find(({ id: objectId }) => objectId === id);
    return object !== undefined && instances.size === object.instances.length;
  });
  if (!full) return "refused";
  return chosen.size === 1 ? "single" : "multiple";
}

const stem = (name: string) => name.replace(/\.(3mf|stl|step|stp)$/i, "").replace(/[/\\\0]/g, "_") || "Untitled";

/**
 * Window STL export (`Plater::export_stl`); targets null runs the File menu
 * all-objects rows, while `selection` carries the current selection for the
 * native suggested filename (`Plater.cpp:10530-10576`).
 */
export async function exportStl(
  targets: readonly WindowStlTarget[] | null,
  multiStls = false,
  selection: readonly WindowStlTarget[] | null = targets,
) {
  const opening = stlSessionOpened();
  const selectedFile = useApp.getState().file;
  await opening;
  const state = useApp.getState();
  if (!selectedFile || state.file !== selectedFile || !state.plater || !state.scene?.objects.length) return;
  const plater = state.plater;
  useApp.setState({ exportNotices: [] });
  try {
    const result = await plater.exportStl(targets, multiStls, selection);
    if (useApp.getState().file !== selectedFile || useApp.getState().plater !== plater) return;
    if (result.names.length === 0 || result.bytes.length === 0) return;
    download(
      result.bytes,
      multiStls ? `${stem(selectedFile.name)}_STLs.zip` : result.names[0]!,
      multiStls ? "application/zip" : "model/stl",
    );
    if (result.notices.length > 0) useApp.setState({ exportNotices: result.notices });
  } catch (error) {
    if (useApp.getState().file === selectedFile) {
      useApp.setState({ exportNotices: [(error as Error).message] });
    }
  }
}

/** Window DRC export (`Plater::export_stl` with `file_type = FT_DRC`). */
export async function exportDrc(
  targets: readonly WindowStlTarget[] | null,
  multiDrcs = false,
  selection: readonly WindowStlTarget[] | null = targets,
) {
  const opening = stlSessionOpened();
  const selectedFile = useApp.getState().file;
  await opening;
  const state = useApp.getState();
  if (!selectedFile || state.file !== selectedFile || !state.plater || !state.scene?.objects.length) return;
  const plater = state.plater;
  useApp.setState({ exportNotices: [] });
  try {
    const result = await plater.exportDrc(targets, multiDrcs, selection, currentPreferences().drcBits);
    if (useApp.getState().file !== selectedFile || useApp.getState().plater !== plater) return;
    if (result.names.length === 0 || result.bytes.length === 0) return;
    download(
      result.bytes,
      multiDrcs ? `${stem(selectedFile.name)}_DRCs.zip` : result.names[0]!,
      multiDrcs ? "application/zip" : "model/drc",
    );
    if (result.notices.length > 0) useApp.setState({ exportNotices: result.notices });
  } catch (error) {
    if (useApp.getState().file === selectedFile) {
      useApp.setState({ exportNotices: [(error as Error).message] });
    }
  }
}

/** File > Export Generic 3MF (`Plater::export_core_3mf`): one unsplit root model. */
export async function exportGeneric3mf() {
  const opening = stlSessionOpened();
  const selectedFile = useApp.getState().file;
  await opening;
  const state = useApp.getState();
  if (!selectedFile || state.file !== selectedFile || !state.plater || !state.scene?.objects.length) return;
  const { file, plater } = state;
  useApp.setState({ exportNotices: [] });
  try {
    const pictures = await captureExportPlatePictures("generic");
    await filamentPicksCommitted();
    const { scene, overrides, processDraft, presetSelection } = useApp.getState();
    let bytes: Uint8Array<ArrayBuffer>;
    if (presetSelection) {
      const { profiles, request } = await profileSliceRequest(scene!, presetSelection, processDraft);
      bytes = await plater.exportGeneric3mfWithProfiles(await presetCatalog(), profiles, request, pictures);
    } else if (scene!.format === "3mf" && file!.kind === "single") {
      bytes = await plater.exportGeneric3mf(await overrideTokens(overrides), pictures);
    } else {
      const tokens = await overrideTokens(overrides);
      bytes =
        file!.kind === "stl-batch" || file!.kind === "step"
          ? await plater.exportGeneric3mf(tokens, pictures)
          : await plater.exportGeneric3mfWithProfiles(
              await presetCatalog(),
              FROM_PROJECT,
              {
                seed: 0,
                placement: "none",
                overrides: tokens,
              },
              pictures,
            );
    }
    if (useApp.getState().file !== selectedFile || useApp.getState().plater !== plater) return;
    download(bytes, `${stem(selectedFile.name)}.3mf`, "model/3mf");
  } catch (error) {
    if (useApp.getState().file === selectedFile) {
      useApp.setState({ exportNotices: [(error as Error).message] });
    }
  }
}

type WindowExportState = ReturnType<typeof useApp.getState>;

/** `can_export_gcode` / `can_export_all_gcode` (`MainFrame.cpp:2062-2096` at v2.5.5). */
export function canExportSlicedFile(state: WindowExportState, all: boolean): boolean {
  const { plater, scene, slice, plateSlices, currentPlate } = state;
  if (!plater || !scene?.objects.length || slice.status === "slicing") return false;
  const plateReady = (sliced: (typeof plateSlices)[number] | undefined) =>
    sliced !== undefined &&
    sliced.gcode.length > 0 &&
    !sliced.gcodeCheckResult.toolpathOutside &&
    sliceReadyForPrint(sliced.gcodeCheckResult);
  if (!all) {
    return slice.status === "done" && plateReady(slice) && plateReady(plateSlices[currentPlate]);
  }
  let anyReady = false;
  for (const [index, plate] of scene.plates.entries()) {
    if (plate.instances.length === 0) continue;
    const printable = plate.instances.some(([objectId, instanceId]) =>
      scene.objects.some(
        (object) =>
          object.id === objectId &&
          object.instances.some(
            (instance) => instance.id[0] === objectId && instance.id[1] === instanceId && instance.printable,
          ),
      ),
    );
    if (!printable) continue;
    const sliced = plateSlices[index];
    if (!plateReady(sliced)) return false;
    anyReady = true;
  }
  return anyReady;
}

/** File > Export plate sliced file... / Export all plate sliced file... (`Plater::export_gcode_3mf`). */
export async function exportSlicedFile(all: boolean) {
  const opening = stlSessionOpened();
  const selectedFile = useApp.getState().file;
  await opening;
  const state = useApp.getState();
  if (!selectedFile || state.file !== selectedFile || !state.plater || !state.scene?.objects.length) return;
  if (!canExportSlicedFile(state, all)) return;
  const plater = state.plater;
  const scene = state.scene;
  const indexes = all
    ? Object.keys(state.plateSlices)
        .map(Number)
        .sort((left, right) => left - right)
    : [state.currentPlate];
  const current = state.slice.status === "done" ? state.slice : state.plateSlices[state.currentPlate];
  if (!current || current.filenameError) {
    useApp.setState({
      exportNotices: [current?.filenameError ?? "The current plate has no finished slice."],
    });
    return;
  }
  const plateIds = indexes.map((index) => scene.plates[index]?.id ?? index + 1);
  const gcodes = indexes.map((index) => state.plateSlices[index]?.gcode ?? new Uint8Array());
  useApp.setState({ exportNotices: [] });
  try {
    const pictures = await captureExportPlatePictures("sliced");
    let bytes: Uint8Array<ArrayBuffer>;
    if (state.presetSelection) {
      const { profiles, request } = await profileSliceRequest(scene, state.presetSelection, state.processDraft);
      const plates = { ids: plateIds, gcodes };
      bytes = await plater.exportSlicedFileWithProfiles(await presetCatalog(), profiles, request, plates, pictures);
    } else {
      bytes = await plater.exportSlicedFile(plateIds, gcodes, await overrideTokens(state.overrides), pictures);
    }
    if (useApp.getState().file !== selectedFile || useApp.getState().plater !== plater) return;
    const name = all ? `${stem(selectedFile.name)}.gcode.3mf` : current.slicedFilename;
    download(bytes, name, "model/3mf");
  } catch (error) {
    if (useApp.getState().file === selectedFile) {
      useApp.setState({ exportNotices: [(error as Error).message] });
    }
  }
}
