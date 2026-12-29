import type { ModelFileDecisions } from "@ares-slicer/wasm";
import { importFiles } from "./actions";
import { askModelFileQuestion } from "./modelFilePrompt";
import { applyRefreshed } from "./platerOps";
import { slicer } from "./slicer";
import { useApp } from "./store";
import { discardSnapshot, takeSnapshot } from "./undoRedo";

const LOADER_FILE = /\.(stl|oltp|obj|amf|drc)$/i;

/** `Plater::add_file`: model files with the named loader add objects to the open project. */
export async function addModels(files: File[]) {
  if (!files.length) return;
  const { plater, scene, currentPlate } = useApp.getState();
  if (!plater || !scene || !files.every((file) => LOADER_FILE.test(file.name))) {
    importFiles(files);
    return;
  }
  const previous = new Set(scene.objects.map(({ id }) => id));
  takeSnapshot(`Import Objects: ${files.map((file) => file.name).join(", ")}`);
  const handles: { handleId: number; decisions: ModelFileDecisions }[] = [];
  let mergeFiles = false;
  let autoDrop = true;
  try {
    for (const file of files) {
      const { handleId, info } = await slicer.readModelFile(new Uint8Array(await file.arrayBuffer()), file.name);
      const decisions: ModelFileDecisions = { mergeMultipart: false };
      if (info.unitHint && !info.useInches) {
        const answer = await askModelFileQuestion(
          "Object too small",
          `The object from file ${file.name} is too small, and may be in meters or inches.\nDo you want to scale to millimeters?`,
        );
        decisions.unitScale = answer?.yes ? info.unitHint : "none";
      }
      if (info.multipart) {
        const answer = await askModelFileQuestion(
          "Multi-part object detected",
          "This file contains several objects positioned at multiple heights.\nInstead of considering them as multiple objects, should they be loaded as a single object with multiple parts?",
        );
        decisions.mergeMultipart = answer?.yes === true;
      }
      handles.push({ handleId, decisions });
    }
    if (files.length > 1) {
      const answer = await askModelFileQuestion(
        "An object with multiple parts was detected",
        "Load these files as a single object with multiple parts?",
        true,
      );
      autoDrop = answer?.autoDrop ?? true;
      mergeFiles = answer?.yes === true;
    }
    if (useApp.getState().plater !== plater) return;
    const layout = await plater.addModelFiles(handles, mergeFiles, autoDrop);
    const refreshed = await applyRefreshed(plater, layout, currentPlate);
    if (!refreshed) return;
    const created = refreshed.objects.filter(({ id }) => !previous.has(id));
    useApp.setState({
      selectedObject: created[0]?.id ?? null,
      selectedInstance: null,
      filamentSelection: created.map(({ id }) => ({ object: id })),
    });
  } catch (error) {
    await discardSnapshot();
    await Promise.all(handles.map(({ handleId }) => slicer.discardModelFile(handleId)));
    if (useApp.getState().plater === plater)
      useApp.setState({ loadError: error instanceof Error ? error.message : String(error) });
  }
}

/** Every openable model/project ending; one accept list for the whole app. */
export const MODEL_FILE_ACCEPT = ".3mf,.stl,.step,.stp,.scad,.zip,.obj,.amf,.drc,.oltp";

const MODEL_FILE_ENDING = /\.(3mf|stl|step|stp|scad|zip|obj|amf|drc|oltp)$/i;
const NAMED_MODEL_FILE = /\.(stl|oltp|obj|amf|drc)$/i;

export const isNamedModelFile = (name: string) => NAMED_MODEL_FILE.test(name);
export const isStepFile = (name: string) => /\.(step|stp)$/i.test(name);
export const isThreeMfFile = (name: string) => /\.3mf$/i.test(name);

/** Saved project and exported G-code stem: the file name without its ending. */
export const modelFileStem = (name: string) => name.replace(MODEL_FILE_ENDING, "");
