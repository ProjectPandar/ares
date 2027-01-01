import type { SearchableAction } from "./rules";
import { speedDialRuns as runs } from "./runs";

export interface SpeedDialCommand {
  id: string;
  title: string;
  group: string;
  icon: string;
  desc?: string;
  input?: "percent" | "tab";
  enabled?: () => boolean;
  run: () => void | Promise<void>;
}

export type SpeedDialAction = SpeedDialCommand &
  SearchableAction & {
    source: string;
    kind: "command";
    mode: string;
  };

/** The native commands Ares has today (`NativeCommands.cpp` rows with an existing Ares function). */
export const SPEED_DIAL_COMMANDS: readonly SpeedDialCommand[] = [
  {
    id: "slice_and_preview",
    title: "Slice and Preview",
    group: "Slice & Export",
    icon: "media_play",
    run: runs.sliceAndPreview,
  },
  { id: "load_project", title: "Load Project", group: "Commands", icon: "menu_open", run: runs.loadProject },
  { id: "save_project", title: "Save Project", group: "Commands", icon: "menu_save", run: runs.saveProject },
  { id: "save_project_as", title: "Save Project As", group: "Commands", icon: "menu_save", run: runs.saveProjectAs },
  { id: "open_preferences", title: "Preferences", group: "Commands", icon: "cog", run: runs.openPreferences },
  { id: "mode_simple", title: "Mode: Simple", group: "Mode", icon: "advanced", run: () => runs.setMode("simple") },
  {
    id: "mode_advanced",
    title: "Mode: Advanced",
    group: "Mode",
    icon: "advanced",
    run: () => runs.setMode("advanced"),
  },
  { id: "mode_expert", title: "Mode: Expert", group: "Mode", icon: "advanced", run: () => runs.setMode("expert") },
  {
    id: "export_gcode",
    title: "Export G-code",
    group: "Slice & Export",
    icon: "custom-gcode_gcode",
    run: runs.exportGcode,
  },
  { id: "export_stl", title: "Export STL", group: "Slice & Export", icon: "save", run: runs.exportStl },
  { id: "export_3mf", title: "Export 3MF", group: "Slice & Export", icon: "menu_save", run: runs.export3mf },
  {
    id: "export_sliced_file",
    title: "Export Sliced File",
    group: "Slice & Export",
    icon: "save",
    run: runs.exportSliced,
  },
  {
    id: "export_all_sliced_file",
    title: "Export All Sliced Files",
    group: "Slice & Export",
    icon: "save",
    run: runs.exportAllSliced,
  },
  { id: "view_top", title: "View: Top", group: "View", icon: "", run: () => runs.view("top") },
  { id: "view_bottom", title: "View: Bottom", group: "View", icon: "", run: () => runs.view("bottom") },
  { id: "view_front", title: "View: Front", group: "View", icon: "", run: () => runs.view("front") },
  { id: "view_rear", title: "View: Rear", group: "View", icon: "", run: () => runs.view("rear") },
  { id: "view_left", title: "View: Left", group: "View", icon: "", run: () => runs.view("left") },
  { id: "view_right", title: "View: Right", group: "View", icon: "", run: () => runs.view("right") },
  { id: "view_iso", title: "View: Isometric", group: "View", icon: "", run: () => runs.view("iso") },
  { id: "view_default", title: "View: Default", group: "View", icon: "", run: () => runs.view("plate") },
  { id: "view_fit_bed", title: "Fit Bed to View", group: "View", icon: "", run: runs.fitBed },
  { id: "obj_delete", title: "Delete Selected", group: "Object", icon: "delete", run: runs.deleteSelected },
  { id: "obj_delete_all", title: "Delete All Objects", group: "Object", icon: "delete", run: runs.deleteAll },
  { id: "obj_mirror_x", title: "Mirror X", group: "Object", icon: "menu_mirror_x", run: () => runs.mirror(0) },
  { id: "obj_mirror_y", title: "Mirror Y", group: "Object", icon: "menu_mirror_y", run: () => runs.mirror(1) },
  { id: "obj_mirror_z", title: "Mirror Z", group: "Object", icon: "menu_mirror_z", run: () => runs.mirror(2) },
  {
    id: "obj_split_objects",
    title: "Split to Objects",
    group: "Object",
    icon: "menu_split_objects",
    run: runs.splitObjects,
  },
  { id: "obj_split_parts", title: "Split to Parts", group: "Object", icon: "menu_split_parts", run: runs.splitParts },
  { id: "obj_center", title: "Center Selected on Plate", group: "Object", icon: "", run: runs.center },
  { id: "obj_drop", title: "Drop to Bed", group: "Object", icon: "toolbar_flatten", run: runs.drop },
  { id: "obj_fit_volume", title: "Scale to Fit Print Volume", group: "Object", icon: "", run: runs.fitVolume },
  {
    id: "obj_instances_up",
    title: "Increase Instances",
    group: "Object",
    icon: "instance_add",
    run: () => runs.instances(true),
  },
  {
    id: "obj_instances_down",
    title: "Decrease Instances",
    group: "Object",
    icon: "instance_remove",
    run: () => runs.instances(false),
  },
  { id: "obj_arrange", title: "Auto-Arrange", group: "Object", icon: "toolbar_arrange", run: runs.arrange },
  { id: "obj_orient", title: "Auto-Orient", group: "Object", icon: "toolbar_orient", run: runs.orient },
  {
    id: "add_primitive_cube",
    title: "Cube",
    group: "Add Primitive",
    icon: "menu_obj_cube",
    run: () => runs.addPrimitive("Cube"),
  },
  {
    id: "add_primitive_cylinder",
    title: "Cylinder",
    group: "Add Primitive",
    icon: "menu_obj_cylinder",
    run: () => runs.addPrimitive("Cylinder"),
  },
  {
    id: "add_primitive_sphere",
    title: "Sphere",
    group: "Add Primitive",
    icon: "menu_obj_sphere",
    run: () => runs.addPrimitive("Sphere"),
  },
  {
    id: "add_primitive_cone",
    title: "Cone",
    group: "Add Primitive",
    icon: "menu_obj_cone",
    run: () => runs.addPrimitive("Cone"),
  },
  {
    id: "add_primitive_disc",
    title: "Disc",
    group: "Add Primitive",
    icon: "menu_obj_disc",
    run: () => runs.addPrimitive("Disc"),
  },
  {
    id: "add_primitive_torus",
    title: "Torus",
    group: "Add Primitive",
    icon: "menu_obj_torus",
    run: () => runs.addPrimitive("Torus"),
  },
  { id: "plate_add", title: "Add Plate", group: "Plate", icon: "toolbar_add_plate", run: runs.addPlate },
  { id: "plate_duplicate", title: "Duplicate Plate", group: "Plate", icon: "menu_copy", run: runs.duplicatePlate },
  { id: "plate_delete", title: "Delete Plate", group: "Plate", icon: "delete", run: runs.deletePlate },
  { id: "plate_rename", title: "Rename Plate", group: "Plate", icon: "plate_name_edit", run: runs.renamePlate },
  {
    id: "plate_toggle_lock",
    title: "Toggle Plate Lock",
    group: "Plate",
    icon: "lock_normal",
    run: runs.togglePlateLock,
  },
  { id: "plate_goto", title: "Go to Plate", group: "Plate", icon: "go_next_plate", run: runs.gotoPlate },
  {
    id: "import_file",
    title: "Import 3MF/STL/STEP/SVG/OBJ/AMF",
    group: "Import",
    icon: "menu_open",
    run: runs.openImport,
  },
  {
    id: "import_zip_archive",
    title: "Import ZIP Archive",
    group: "Import",
    icon: "menu_open",
    run: runs.openZipImport,
  },
  { id: "import_configs", title: "Import Configs", group: "Import", icon: "menu_open", run: runs.openConfigImport },
  {
    id: "export_stl_multi",
    title: "Export All Objects as STLs",
    group: "Export",
    icon: "save",
    run: runs.exportStlMulti,
  },
  {
    id: "export_toolpaths_obj",
    title: "Export Toolpaths as OBJ",
    group: "Export",
    icon: "custom-gcode_gcode",
    run: runs.exportToolpathsObj,
  },
  { id: "help_keyboard_shortcuts", title: "Keyboard Shortcuts", group: "Help", icon: "", run: runs.openShortcuts },
  { id: "help_setup_wizard", title: "Setup Wizard", group: "Help", icon: "", run: runs.openSetupWizard },
  {
    id: "help_about",
    title: "About OrcaSlicer",
    group: "Help",
    icon: "OrcaSlicer_gradient_circle",
    run: runs.openAbout,
  },
];

export function speedDialPool(): SpeedDialAction[] {
  return SPEED_DIAL_COMMANDS.map((command) => ({
    ...command,
    source: "OrcaSlicer",
    kind: "command" as const,
    mode: "simple",
  })).sort((a, b) => {
    if (a.title !== b.title) return a.title < b.title ? -1 : 1;
    if (a.source !== b.source) return a.source < b.source ? -1 : 1;
    return a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
  });
}
