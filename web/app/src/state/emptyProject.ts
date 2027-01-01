/** The empty project's session (`Plater::new_project`, `Plater.cpp:16064-16188`): one empty plate. */
import { emptyProfileRequest } from "./loadGeometry";
import { installVendors } from "./presets";
import { slicer } from "./slicer";
import { type PresetSelection, useApp } from "./store";

let pending: Promise<boolean> | null = null;

/** Creates the empty project session when the engine and a printer selection are ready. */
export function ensureEmptyProject(selection?: PresetSelection | null): Promise<boolean> {
  if (pending) return pending;
  pending = create(selection).finally(() => {
    pending = null;
  });
  return pending;
}

async function create(selectionArg?: PresetSelection | null): Promise<boolean> {
  const state = useApp.getState();
  if (state.plater && state.scene) return true;
  if (state.file) return false;
  const selection = selectionArg ?? state.presetSelection;
  if (
    !selection?.printer ||
    !selection.process ||
    selection.filaments.length === 0 ||
    selection.filaments.some((filament) => !filament)
  )
    return false;
  const { catalog, profiles, options } = await emptyProfileRequest(selection);
  const plater = await slicer.createPlaterSessionEmptyWithProfiles(catalog, profiles, options);
  await installVendors(plater);
  const scene = await plater.scene();
  const now = useApp.getState();
  if (now.file || now.plater) {
    void plater.free();
    return false;
  }
  useApp.setState({
    plater,
    scene: { ...scene, format: "3mf" },
    sessionSettings: scene.settings ?? null,
    file: null,
    projectFile: null,
    projectName: null,
    currentPlate: 0,
    arrange: null,
    arrangeError: undefined,
    plateTicksError: undefined,
    plateImex: null,
    orienting: false,
    orientError: undefined,
    plateSlices: {},
    plateErrors: {},
    allPlatesStats: false,
    typedSettings: null,
    selectedObject: null,
    selectedInstance: null,
    filamentSelection: [],
    layerRangeSelection: null,
    layerRangeHint: null,
    optionJump: null,
    spiralVasePrompt: null,
    slice: { status: "idle" },
    loadError: undefined,
    saveError: undefined,
    exportError: undefined,
    loadWarning: undefined,
    invalidValues: undefined,
    plateInfoNotice: undefined,
    exportFinishedNotice: undefined,
    wipeTowerNotices: [],
    cgalFinishedNotice: null,
    paintingRemovedNotice: null,
    objectInfoLoad: null,
    openingStlSession: false,
  });
  return true;
}
