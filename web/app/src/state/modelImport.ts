import type { ModelFileDecisions, ModelFileInfo, PlaterSession, ProfileSliceOptions, Scene } from "@ares-slicer/wasm";
import { loadArrangeSettings, readArrangeSettings } from "./arrange";
import { beginSessionImport, handOffPreviousSession } from "./importSession";
import { invalidValuesWarning } from "./loadText";
import { askModelFilePrompt } from "./modelPrompt";
import { presetCatalog } from "./presetCatalog";
import { filamentPicksCommitted, installVendors, sessionRestored, updateCompatible } from "./presets";
import { overrideTokens } from "./presetSlice";
import { seedNozzleCount } from "./nozzleCount";
import { updatePrinterPanel } from "./printer";
import { slicer } from "./slicer";
import { rememberOpenedModelSession } from "./stlSession";
import { type ModelFile, type PresetSelection, useApp } from "./store";

const UNIT_QUESTION =
  "The object from file %NAME% is too small, and may be in meters or inches.\nDo you want to scale to millimeters?";
const MULTIPART_QUESTION =
  "This file contains several objects positioned at multiple heights.\nInstead of considering them as multiple objects, should the file be loaded as a single object with multiple parts?\n";

async function askQuestions(file: File, info: ModelFileInfo, decisions: ModelFileDecisions) {
  if (info.zeroVolumeRemoved > 0)
    await askModelFilePrompt("zeroVolume", "Objects with zero volume removed", "The volume of the object is zero");
  if (!info.useInches && info.unitHint) {
    const yes = await askModelFilePrompt("unit", "Object too small", UNIT_QUESTION.replace("%NAME%", file.name));
    if (yes) decisions.unitScale = info.unitHint;
  }
  if (info.multipart) {
    const yes = await askModelFilePrompt("multipart", "Multi-part object detected", MULTIPART_QUESTION);
    if (yes) decisions.mergeMultipart = true;
  }
}

async function modelProfileRequest(selection: PresetSelection) {
  const options: ProfileSliceOptions = {
    plate: 1,
    seed: 0,
    placement: "center",
    overrides: selection.filamentProject ? await overrideTokens(selection.filamentProject) : undefined,
  };
  return {
    selection: { machine: selection.printer, process: selection.process!, filaments: selection.filaments },
    options,
  };
}

/** `Plater::load_files` for a named model file (OBJ, AMF, DRC, OLTP or STL). */
export async function importModelFile(file: File, savedDecisions?: ModelFileDecisions) {
  const isCurrent = beginSessionImport();
  useApp.setState({
    loadingFile: true,
    loadError: undefined,
    loadWarning: undefined,
    invalidValues: undefined,
    plateInfoNotice: undefined,
    exportFinishedNotice: undefined,
    saveError: undefined,
  });
  let handleId: number | null = null;
  let candidate: PlaterSession | null = null;
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    // GUI_App::on_init_inner selects the stored presets before the plater takes a file (GUI_App.cpp:3713).
    await sessionRestored;
    // A pending filament pick commits before the load reads the selection, as its event ends before this one.
    await filamentPicksCommitted();
    if (!isCurrent()) return;
    const read = await slicer.readModelFile(bytes, file.name);
    handleId = read.handleId;
    if (!isCurrent()) return;
    const { info } = read;
    const decisions: ModelFileDecisions = savedDecisions ? { ...savedDecisions } : {};
    if (!savedDecisions) {
      await askQuestions(file, info, decisions);
      if (!isCurrent()) return;
    }
    const state = useApp.getState();
    const replacesProject = Boolean(state.scene?.settings);
    // Plater.cpp:9451-9622 loads project presets only for a project; a model file keeps the selection,
    // while a replaced project's palette and flush data go with that project.
    const selection = state.presetSelection;
    const nextSelection = selection && replacesProject ? { ...selection, filamentProject: undefined } : selection;
    const complete = Boolean(
      nextSelection &&
      nextSelection.process &&
      nextSelection.filaments.length > 0 &&
      nextSelection.filaments.every(Boolean),
    );
    let plater: PlaterSession | null = null;
    let finished: Scene;
    if (complete) {
      const { selection: profiles, options } = await modelProfileRequest(nextSelection!);
      const result = await slicer.finishModelFileWithProfiles(
        handleId,
        decisions,
        await presetCatalog(),
        profiles,
        options,
      );
      handleId = null;
      candidate = result.session;
      plater = candidate;
      await installVendors(plater);
      if (!isCurrent()) return;
      finished = result.scene;
    } else {
      finished = await slicer.finishModelFile(handleId, decisions);
      handleId = null;
    }
    if (!isCurrent()) return;
    const scene: Scene = { ...finished, settings: null };
    const loadWarning = info.colorsDropped ? "The colours were left out of this model." : undefined;
    const invalidValues = plater ? invalidValuesWarning(await plater.invalidValues()) : undefined;
    const arrange = plater ? await readArrangeSettings(plater) : null;
    if (!isCurrent()) return;
    const previous = useApp.getState().plater;
    const modelFile: ModelFile = { kind: "model", name: file.name, bytes, decisions };
    useApp.setState({
      presetSelection: nextSelection,
      file: modelFile,
      scene,
      plater,
      currentPlate: 0,
      arrange,
      importMessage: undefined,
      arrangeError: undefined,
      orienting: false,
      orientError: undefined,
      plateSlices: {},
      plateErrors: {},
      typedSettings: null,
      selectedObject: null,
      selectedInstance: null,
      filamentSelection: [],
      optionJump: null,
      overrides: {},
      slice: { status: "idle" },
      loadWarning,
      invalidValues,
      plateInfoNotice: undefined,
      exportFinishedNotice: undefined,
      wipeTowerNotices: [],
    });
    if (plater && nextSelection) {
      rememberOpenedModelSession(
        modelFile,
        nextSelection,
        {
          vendors: useApp.getState().vendors,
          presetImports: useApp.getState().presetImports,
        },
        plater,
        finished,
      );
    }
    candidate = null;
    await handOffPreviousSession(plater, previous, Boolean(nextSelection));
    if (!isCurrent()) return;
    if (plater) await loadArrangeSettings(plater);
    if (!isCurrent()) return;
    if (plater) {
      const { selectPlate } = await import("./plates");
      await selectPlate(0);
    }
    if (!isCurrent()) return;
    if (nextSelection) await updateCompatible();
    else {
      await updatePrinterPanel();
      if (isCurrent()) await seedNozzleCount();
    }
  } catch (error) {
    if (isCurrent()) useApp.setState({ loadError: (error as Error).message });
  } finally {
    if (handleId !== null) void slicer.discardModelFile(handleId);
    if (candidate) void candidate.free();
    if (isCurrent()) useApp.setState({ loadingFile: false });
  }
}
