/** Command metadata for the native commands Ares has today; actions.ts attaches the run functions. */
export interface SpeedDialCatalogEntry {
  id: string;
  title: string;
  group: string;
  icon: string;
  desc?: string;
  input?: "percent" | "tab";
}

export const SPEED_DIAL_CATALOG = [
  {
    id: "slice_and_preview",
    title: "Slice and Preview",
    group: "Slice & Export",
    icon: "media_play",
  },
  {
    id: "go_to_layer",
    title: "Go to layer (percent)",
    group: "Commands",
    icon: "height_range_layer",
    input: "percent",
  },
  { id: "go_to_tab", title: "Go to tab...", group: "Commands", icon: "", input: "tab" },
  { id: "load_project", title: "Load Project", group: "Commands", icon: "menu_open" },
  { id: "save_project", title: "Save Project", group: "Commands", icon: "menu_save" },
  { id: "save_project_as", title: "Save Project As", group: "Commands", icon: "menu_save" },
  {
    id: "open_preferences",
    title: "Preferences",
    group: "Commands",
    icon: "cog",
    desc: "Open the Preferences dialog.",
  },
  { id: "mode_simple", title: "Mode: Simple", group: "Mode", icon: "advanced" },
  { id: "mode_advanced", title: "Mode: Advanced", group: "Mode", icon: "advanced" },
  { id: "mode_expert", title: "Mode: Expert", group: "Mode", icon: "advanced" },
  {
    id: "export_gcode",
    title: "Export G-code",
    group: "Slice & Export",
    icon: "custom-gcode_gcode",
  },
  { id: "export_stl", title: "Export STL", group: "Slice & Export", icon: "save" },
  { id: "export_3mf", title: "Export 3MF", group: "Slice & Export", icon: "menu_save" },
  {
    id: "export_sliced_file",
    title: "Export Sliced File",
    group: "Slice & Export",
    icon: "save",
  },
  {
    id: "export_all_sliced_file",
    title: "Export All Sliced Files",
    group: "Slice & Export",
    icon: "save",
  },
  { id: "view_top", title: "View: Top", group: "View", icon: "" },
  { id: "view_bottom", title: "View: Bottom", group: "View", icon: "" },
  { id: "view_front", title: "View: Front", group: "View", icon: "" },
  { id: "view_rear", title: "View: Rear", group: "View", icon: "" },
  { id: "view_left", title: "View: Left", group: "View", icon: "" },
  { id: "view_right", title: "View: Right", group: "View", icon: "" },
  { id: "view_iso", title: "View: Isometric", group: "View", icon: "" },
  { id: "view_default", title: "View: Default", group: "View", icon: "" },
  { id: "view_fit_bed", title: "Fit Bed to View", group: "View", icon: "" },
  { id: "obj_delete", title: "Delete Selected", group: "Object", icon: "delete" },
  { id: "obj_delete_all", title: "Delete All Objects", group: "Object", icon: "delete" },
  { id: "obj_mirror_x", title: "Mirror X", group: "Object", icon: "menu_mirror_x" },
  { id: "obj_mirror_y", title: "Mirror Y", group: "Object", icon: "menu_mirror_y" },
  { id: "obj_mirror_z", title: "Mirror Z", group: "Object", icon: "menu_mirror_z" },
  {
    id: "obj_split_objects",
    title: "Split to Objects",
    group: "Object",
    icon: "menu_split_objects",
  },
  { id: "obj_split_parts", title: "Split to Parts", group: "Object", icon: "menu_split_parts" },
  { id: "obj_center", title: "Center Selected on Plate", group: "Object", icon: "" },
  { id: "obj_drop", title: "Drop to Bed", group: "Object", icon: "toolbar_flatten" },
  { id: "obj_fit_volume", title: "Scale to Fit Print Volume", group: "Object", icon: "" },
  { id: "obj_instances_up", title: "Increase Instances", group: "Object", icon: "instance_add" },
  {
    id: "obj_instances_down",
    title: "Decrease Instances",
    group: "Object",
    icon: "instance_remove",
  },
  { id: "obj_arrange", title: "Auto-Arrange", group: "Object", icon: "toolbar_arrange" },
  { id: "obj_orient", title: "Auto-Orient", group: "Object", icon: "toolbar_orient" },
  { id: "add_primitive_cube", title: "Cube", group: "Add Primitive", icon: "menu_obj_cube" },
  {
    id: "add_primitive_cylinder",
    title: "Cylinder",
    group: "Add Primitive",
    icon: "menu_obj_cylinder",
  },
  {
    id: "add_primitive_sphere",
    title: "Sphere",
    group: "Add Primitive",
    icon: "menu_obj_sphere",
  },
  { id: "add_primitive_cone", title: "Cone", group: "Add Primitive", icon: "menu_obj_cone" },
  { id: "add_primitive_disc", title: "Disc", group: "Add Primitive", icon: "menu_obj_disc" },
  { id: "add_primitive_torus", title: "Torus", group: "Add Primitive", icon: "menu_obj_torus" },
  { id: "plate_add", title: "Add Plate", group: "Plate", icon: "toolbar_add_plate" },
  { id: "plate_duplicate", title: "Duplicate Plate", group: "Plate", icon: "menu_copy" },
  { id: "plate_delete", title: "Delete Plate", group: "Plate", icon: "delete" },
  { id: "plate_rename", title: "Rename Plate", group: "Plate", icon: "plate_name_edit" },
  {
    id: "plate_toggle_lock",
    title: "Toggle Plate Lock",
    group: "Plate",
    icon: "lock_normal",
  },
  { id: "plate_goto", title: "Go to Plate", group: "Plate", icon: "go_next_plate" },
  {
    id: "import_file",
    title: "Import 3MF/STL/STEP/SVG/OBJ/AMF",
    group: "Import",
    icon: "menu_open",
  },
  {
    id: "import_zip_archive",
    title: "Import ZIP Archive",
    group: "Import",
    icon: "menu_open",
  },
  { id: "import_configs", title: "Import Configs", group: "Import", icon: "menu_open" },
  {
    id: "export_stl_multi",
    title: "Export All Objects as STLs",
    group: "Export",
    icon: "save",
  },
  {
    id: "export_toolpaths_obj",
    title: "Export Toolpaths as OBJ",
    group: "Export",
    icon: "custom-gcode_gcode",
  },
  { id: "help_keyboard_shortcuts", title: "Keyboard Shortcuts", group: "Help", icon: "" },
  { id: "help_setup_wizard", title: "Setup Wizard", group: "Help", icon: "" },
  {
    id: "help_about",
    title: "About OrcaSlicer",
    group: "Help",
    icon: "OrcaSlicer_gradient_circle",
  },
] as const satisfies readonly SpeedDialCatalogEntry[];

export type SpeedDialCommandId = (typeof SPEED_DIAL_CATALOG)[number]["id"];
