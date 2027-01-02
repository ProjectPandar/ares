import { shortcutHost } from "../shortcuts/host";
import { slicePlate } from "../state/actions";
import { setMode } from "../state/appearance";
import { arrange } from "../state/arrange";
import { deleteSelection, selectedInstanceKeys } from "../state/clipboard";
import { requestEmbossOpen } from "../state/embossController";
import { addEmbossObjectFromMenu } from "../state/embossText";
import { exportDrc, exportGeneric3mf, exportStl, exportSlicedFile } from "../state/exports";
import { exportGcode } from "../state/gcodeExport";
import { loadHandyModel } from "../state/handyModels";
import { addSvgObject } from "../state/svgText";
import { requestSvgOpen } from "../state/svgController";
import { showToolError } from "../state/toolError";
import {
  addPlate,
  autoOrient,
  centerObjects,
  changeInstances,
  deleteAllObjects,
  deletePlate,
  dropObjects,
  duplicatePlate,
  lockPlate,
  mirrorInstance,
  scaleToFit,
  selectPlate,
} from "../state/plates";
import { splitToObjects, splitToParts } from "../state/platerOps";
import { addPrimitive } from "../state/primitiveSize";
import { promptSaveProjectAs, saveProject } from "../state/saveProject";
import { splitAvailability } from "../state/split";
import { useApp } from "../state/store";
import { moveLayerThumb } from "../state/previewActions";
import { exportToolpathsObj } from "../state/toolpathExport";
import { setProjectionView, useViewMenu } from "../viewport/viewMenuState";
import type { SpeedDialCommandId } from "./catalog";

const state = () => useApp.getState();
type AppState = ReturnType<typeof state>;

function selectedObjectIndex(current: AppState) {
  const first = current.filamentSelection[0];
  const id = first?.object ?? current.selectedObject;
  if (id === null || id === undefined || !current.scene) return null;
  const object = current.scene.objects.findIndex((candidate) => candidate.id === id);
  return object < 0 ? null : object;
}

function selectedInstance(current: AppState) {
  return current.filamentSelection[0]?.instance ?? current.selectedInstance ?? 0;
}

function splitTargets(current: AppState) {
  const selection = current.filamentSelection;
  const selected = current.selectedObject;
  return selection.length === 1 ? selection : selection.length === 0 && selected !== null ? [{ object: selected }] : [];
}

function splitReady(current: AppState) {
  return (
    !!current.plater &&
    !current.loadingFile &&
    !current.arranging &&
    !current.orienting &&
    current.slice.status !== "slicing"
  );
}

function goToLayer(param = "") {
  const pct = Number.parseFloat(param);
  if (!Number.isFinite(pct) || pct < 0 || pct > 100) return;
  shortcutHost().navigate!("/preview");
  const current = state();
  const toolpaths = current.slice.status === "done" ? current.slice.toolpaths : null;
  if (!toolpaths || toolpaths.layerZs.length === 0) return;
  const max = toolpaths.layerZs.length - 1;
  moveLayerThumb(1, Math.round((pct / 100) * max));
}

function goToTab(id = "") {
  if (id === "prepare") shortcutHost().navigate!("/prepare");
  else if (id === "preview") shortcutHost().navigate!("/preview");
  else if (id === "devices") shortcutHost().navigate!("/devices");
}

function mirror(axis: 0 | 1 | 2) {
  const current = state();
  const index = selectedObjectIndex(current);
  if (index !== null) void mirrorInstance({ object: index, instance: selectedInstance(current) }, axis);
}

function prepareView() {
  shortcutHost().navigate!("/prepare");
}

function calibration(kind: "temperature" | "pressureAdvance" | "flowRate") {
  prepareView();
  useApp.setState({ calibrationDialog: kind });
}

function addText() {
  prepareView();
  void addEmbossObjectFromMenu()
    .then((target) => {
      if (target) requestEmbossOpen();
    })
    .catch(showToolError);
}

function addSvg() {
  const input = document.createElement("input");
  input.type = "file";
  input.accept = ".svg";
  input.addEventListener("change", () => {
    const file = input.files?.[0];
    if (!file) return;
    prepareView();
    void addSvgObject(file)
      .then((target) => {
        if (target) requestSvgOpen();
      })
      .catch(showToolError);
  });
  input.click();
}

function handy(index: number) {
  return () => {
    prepareView();
    void loadHandyModel(index);
  };
}

export const runs: Record<SpeedDialCommandId, (param?: string) => void | Promise<void>> = {
  go_to_layer: goToLayer,
  go_to_tab: goToTab,
  slice_and_preview: () => {
    void slicePlate();
    shortcutHost().navigate!("/preview");
  },
  load_project: () => shortcutHost().openProjectDialog!(),
  save_project: () => void saveProject(),
  save_project_as: () => void promptSaveProjectAs(),
  open_preferences: () => shortcutHost().openPreferences!(),
  mode_simple: () => setMode("simple"),
  mode_advanced: () => setMode("advanced"),
  mode_expert: () => setMode("expert"),
  export_gcode: () => exportGcode(),
  export_stl: () => void exportStl(null, false, state().filamentSelection),
  export_3mf: () => void exportGeneric3mf(),
  export_sliced_file: () => void exportSlicedFile(false),
  export_all_sliced_file: () => void exportSlicedFile(true),
  calib_temperature: () => calibration("temperature"),
  calib_pressure_advance: () => calibration("pressureAdvance"),
  calib_flow_ratio: () => calibration("flowRate"),
  view_top: () => shortcutHost().setView!("top"),
  view_bottom: () => shortcutHost().setView!("bottom"),
  view_front: () => shortcutHost().setView!("front"),
  view_rear: () => shortcutHost().setView!("rear"),
  view_left: () => shortcutHost().setView!("left"),
  view_right: () => shortcutHost().setView!("right"),
  view_iso: () => shortcutHost().setView!("iso"),
  view_default: () => shortcutHost().setView!("plate"),
  view_fit_bed: () => shortcutHost().fitBed!(),
  view_toggle_perspective: () => setProjectionView(!useViewMenu.getState().perspective),
  obj_delete: () => void deleteSelection(),
  obj_delete_all: () => void deleteAllObjects(),
  obj_mirror_x: () => mirror(0),
  obj_mirror_y: () => mirror(1),
  obj_mirror_z: () => mirror(2),
  obj_split_objects: () => {
    const current = state();
    const split = splitReady(current) ? splitAvailability(current.scene, splitTargets(current)) : null;
    if (split?.toObjects) void splitToObjects(split.object);
  },
  obj_split_parts: () => {
    const current = state();
    const split = splitReady(current) ? splitAvailability(current.scene, splitTargets(current)) : null;
    if (split?.toParts) void splitToParts(split.object, split.volumeIndex);
  },
  obj_center: () => {
    const index = selectedObjectIndex(state());
    if (index !== null) void centerObjects([index]);
  },
  obj_drop: () => {
    const keys = selectedInstanceKeys(state());
    if (keys.length) void dropObjects(keys);
  },
  obj_fit_volume: () => {
    const current = state();
    const index = selectedObjectIndex(current);
    if (index !== null) void scaleToFit({ object: index, instance: selectedInstance(current) });
  },
  obj_instances_up: () => {
    const index = selectedObjectIndex(state());
    if (index !== null) void changeInstances(index, true);
  },
  obj_instances_down: () => {
    const index = selectedObjectIndex(state());
    if (index !== null) void changeInstances(index, false);
  },
  obj_arrange: () => void arrange(),
  obj_orient: () => void autoOrient(),
  add_primitive_cube: () => void addPrimitive("Cube"),
  add_primitive_cylinder: () => void addPrimitive("Cylinder"),
  add_primitive_sphere: () => void addPrimitive("Sphere"),
  add_primitive_cone: () => void addPrimitive("Cone"),
  add_primitive_disc: () => void addPrimitive("Disc"),
  add_primitive_torus: () => void addPrimitive("Torus"),
  add_primitive_text: addText,
  add_primitive_svg: addSvg,
  add_handy_orca_cube: handy(0),
  add_handy_orcasliced_combo: handy(1),
  add_handy_orca_badge: handy(2),
  add_handy_orca_tolerance_test: handy(3),
  add_handy_3dbenchy: handy(4),
  add_handy_cali_cat: handy(5),
  add_handy_autodesk_fdm_test: handy(6),
  add_handy_voron_cube: handy(7),
  add_handy_stanford_bunny: handy(8),
  add_handy_orca_string_hell: handy(9),
  plate_add: () => void addPlate(),
  plate_duplicate: () => void duplicatePlate(),
  plate_delete: () => void deletePlate(state().currentPlate),
  plate_rename: () => {
    const current = state();
    useApp.setState({
      plateNameDialog: {
        plate: current.currentPlate,
        name: current.scene?.plates[current.currentPlate]?.name ?? "",
      },
    });
  },
  plate_toggle_lock: () => {
    const current = state();
    const plate = current.scene?.plates[current.currentPlate];
    if (plate) void lockPlate(current.currentPlate, !plate.locked);
  },
  // No palette param here: NativeCommands.cpp:491-508 parses "" as 0 and selects the first plate.
  plate_goto: () => void selectPlate(0),
  import_file: () => shortcutHost().openImportDialog!(),
  import_zip_archive: () => document.querySelector<HTMLInputElement>('[data-testid="zip-import-input"]')?.click(),
  import_configs: () => document.querySelector<HTMLInputElement>('[data-testid="preset-import-input"]')?.click(),
  export_stl_multi: () => void exportStl(null, true, state().filamentSelection),
  export_drc_single: () => void exportDrc(null, false, state().filamentSelection),
  export_drc_multi: () => void exportDrc(null, true, state().filamentSelection),
  export_toolpaths_obj: () => void exportToolpathsObj(),
  export_config: () => useApp.setState({ presetExportOpen: true }),
  help_keyboard_shortcuts: () => shortcutHost().openShortcuts!(),
  help_setup_wizard: () => useApp.setState({ wizard: "first-run" }),
  help_tip_of_the_day: () => useApp.setState({ dailyTipsOpen: true }),
  help_about: () => shortcutHost().openAbout!(),
};
