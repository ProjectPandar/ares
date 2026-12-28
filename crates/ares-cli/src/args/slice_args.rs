use clap::{
    ArgGroup, Parser,
    builder::{OsStringValueParser, TypedValueParser},
};
use std::path::{Path, PathBuf};

use super::{ActionOrder, ProjectActionArgs, parse_cli_bool, parse_cli_int};

#[derive(Parser)]
#[command(group(
    ArgGroup::new("action")
        .args(["selection", "export_stl", "export_stls"])
        .multiple(true)
))]
pub(crate) struct SliceArgs {
    #[command(flatten)]
    pub(crate) plugin: crate::plugin::PluginArgs,
    /// Native data directory used for AppConfig and selected user presets
    #[arg(long)]
    pub(crate) datadir: Option<PathBuf>,
    /// Complete preset catalog supplied explicitly for project-derived refresh
    #[arg(long, conflicts_with_all = ["load_filaments", "resources_dir"])]
    pub(crate) project_preset_catalog: Option<PathBuf>,
    /// Refresh unlisted project values from the retained system presets
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, require_equals = true, default_value_t = false, default_missing_value = "1", value_parser = parse_cli_bool)]
    pub(crate) uptodate: bool,
    /// Flattened machine/process refresh files, `;` separated
    #[arg(long, conflicts_with = "project_preset_catalog")]
    pub(crate) uptodate_settings: Option<String>,
    /// Flattened refresh files in project filament slot order, `;` separated
    #[arg(long, conflicts_with = "project_preset_catalog")]
    pub(crate) uptodate_filaments: Option<String>,
    #[arg(long)]
    pub(crate) options: Option<PathBuf>,
    /// 1-based plate number to slice for multi-plate 3MF projects
    #[arg(long)]
    pub(crate) plate: Option<u32>,
    /// Orient model objects: 0 disables, 1 forces, other integers retain automatic eligibility
    #[arg(long, allow_hyphen_values = true, value_parser = parse_cli_int)]
    pub(crate) orient: Option<i32>,
    /// Collect the positional models' volumes into a single assembly
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, require_equals = true, default_value_t = false, default_missing_value = "1", value_parser = parse_cli_bool)]
    pub(crate) assemble: bool,
    /// Load assembly plates from a JSON manifest
    #[arg(long)]
    pub(crate) load_assemble_list: Option<PathBuf>,
    #[arg(long, hide = true, num_args = 0..=1, default_missing_value = "")]
    pub(crate) assemble_list: Option<String>,
    /// Retain assembly placement (0) or arrange positional STL parts (1, with --slice 0 and --outputdir).
    #[arg(long, allow_hyphen_values = true, value_parser = parse_cli_int)]
    pub(crate) arrange: Option<i32>,
    /// Allow rotation when arranging assembly inputs.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true",
        default_value_t = false, action = clap::ArgAction::Set, overrides_with = "allow_rotations",
        value_parser = parse_cli_bool)]
    pub(crate) allow_rotations: bool,
    /// Override Y-axis alignment when arranging assembly inputs.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true",
        action = clap::ArgAction::Set, overrides_with = "align_to_y_axis", value_parser = parse_cli_bool)]
    pub(crate) align_to_y_axis: Option<bool>,
    /// Allow different filament colors on one plate when arranging assembly inputs.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true",
        action = clap::ArgAction::Set, overrides_with = "allow_multicolor_oneplate", value_parser = parse_cli_bool)]
    pub(crate) allow_multicolor_oneplate: Option<bool>,
    /// Avoid the Bambu first-layer extrusion calibration region when arranging assembly lists.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true",
        default_value_t = false, action = clap::ArgAction::Set,
        overrides_with = "avoid_extrusion_cali_region", value_parser = parse_cli_bool)]
    pub(crate) avoid_extrusion_cali_region: bool,
    #[arg(long = "clone-objects", allow_hyphen_values = true)]
    clone_objects_raw: Vec<String>,
    #[arg(skip)]
    pub(crate) clone_objects: Vec<i32>,
    #[arg(long = "load-filament-ids", allow_hyphen_values = true)]
    load_filament_ids_raw: Vec<String>,
    #[arg(skip)]
    pub(crate) load_filament_ids: Vec<i32>,
    /// Resource root containing profiles/BBL/machine_full (default: resources beside the executable)
    #[arg(long)]
    pub(crate) resources_dir: Option<PathBuf>,
    /// Write the G-code processor move vertices as CSV (3MF input only)
    #[arg(long)]
    pub(crate) dump_moves: Option<PathBuf>,
    /// JSON object of user option overrides `{key: string|string[]}`
    /// applied on the project-settings layer (3MF input only; M854)
    #[arg(long)]
    pub(crate) overrides: Option<String>,
    /// OrcaSlicer-native preset files, `;` separated (machine;process;
    /// `PrintConfig.cpp:10890-10895`)
    #[arg(long)]
    pub(crate) load_settings: Option<String>,
    /// OrcaSlicer-native filament preset files, `;` separated, with empty slots dropped.
    #[arg(long)]
    pub(crate) load_filaments: Option<String>,
    /// Load a Pandar Hub printer JSON and sync its AMS trays before slicing.
    #[arg(long, value_name = "FILE")]
    pub(crate) load_hub_ams: Option<PathBuf>,
    /// Print each slicing status to stderr as `Percent N: text` (`PrintBase.cpp:123-128`)
    #[arg(long)]
    pub(crate) progress: bool,
    /// Allow filaments with incompatible nozzle temperatures to be printed together.
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, require_equals = true,
        default_value = "false", default_missing_value = "true", value_parser = parse_cli_bool)]
    pub(crate) allow_mix_temp: bool,
    #[command(flatten)]
    pub(crate) project_actions: ProjectActionArgs,
    #[arg(
        long,
        action = clap::ArgAction::Set,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        default_value_t = false,
        value_parser = parse_cli_bool,
    )]
    pub(crate) allow_newer_file: bool,

    #[arg(
        short = 'o',
        required_unless_present_any = [
            "selection",
            "export_stl",
            "export_stls",
            "repair"
        ]
    )]
    pub(crate) output: Option<PathBuf>,
    /// Slice all 3MF plates (0) or the given one-based plate number.
    #[arg(long = "slice", allow_negative_numbers = true, conflicts_with_all = ["output", "plate", "dump_moves"], value_parser = parse_cli_int)]
    pub(crate) selection: Option<i32>,
    /// Write one binary STL per object under the stl output subdirectory.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true", value_parser = parse_cli_bool)]
    pub(crate) export_stl: Option<bool>,
    /// Write one binary STL per object under the supplied directory.
    #[arg(long, value_name = "DIRECTORY", value_parser = OsStringValueParser::new().map(PathBuf::from))]
    pub(crate) export_stls: Option<PathBuf>,
    /// Apply exact mesh cleanup before STL export.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true", value_parser = parse_cli_bool)]
    pub(crate) repair: Option<bool>,
    /// Infer meters or inches and convert the model to millimeters.
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, require_equals = true, default_value_t = false, default_missing_value = "1", value_parser = parse_cli_bool)]
    pub(crate) convert_unit: bool,
    /// Write plate_<n>.gcode in this directory for the --slice action or an export action.
    #[arg(long, requires = "action", value_parser = OsStringValueParser::new().map(PathBuf::from))]
    pub(crate) outputdir: Option<PathBuf>,
    #[arg(long)]
    pub(crate) min_save: Option<u32>,
    #[arg(long)]
    pub(crate) load_slicedata: Option<PathBuf>,
    #[arg(long)]
    pub(crate) export_slicedata: Option<PathBuf>,
    #[arg(skip)]
    pub(crate) actions: ActionOrder,
    #[arg(skip)]
    pub(crate) print_overrides: ares_core::ConfigOverrides,
    #[arg(value_name = "INPUT")]
    pub(crate) inputs: Vec<PathBuf>,
}

impl SliceArgs {
    pub(crate) fn resolve_int_lists(&mut self) {
        self.clone_objects =
            super::cli_int_lists::parse_int_lists(&self.clone_objects_raw, "clone-objects");
        self.load_filament_ids =
            super::cli_int_lists::parse_int_lists(&self.load_filament_ids_raw, "load-filament-ids");
    }

    pub(crate) fn input(&self) -> &Path {
        &self.inputs[0]
    }

    pub(crate) fn output(&self) -> &std::path::Path {
        self.output
            .as_deref()
            .unwrap_or_else(|| std::path::Path::new(""))
    }
}

impl super::DirectSliceArgs {
    pub(crate) fn into_slice_args(self) -> SliceArgs {
        SliceArgs {
            plugin: crate::plugin::PluginArgs::default(),
            datadir: self.datadir,
            project_preset_catalog: None,
            uptodate: self.uptodate,
            uptodate_settings: self.uptodate_settings,
            uptodate_filaments: self.uptodate_filaments,
            options: None,
            plate: None,
            orient: self.orient.map(i32::from),
            assemble: self.assemble,
            load_assemble_list: self.load_assemble_list,
            assemble_list: None,
            arrange: self.arrange.cli_value(),
            allow_rotations: self.arrange.allow_rotations,
            align_to_y_axis: self.arrange.align_to_y_axis,
            allow_multicolor_oneplate: self.arrange.allow_multicolor_oneplate,
            avoid_extrusion_cali_region: self.arrange.avoid_extrusion_cali_region,
            clone_objects_raw: Vec::new(),
            clone_objects: self.clone_objects,
            load_filament_ids_raw: Vec::new(),
            load_filament_ids: self.load_filament_ids,
            resources_dir: None,
            dump_moves: None,
            overrides: None,
            load_settings: self.load_settings.map(|list| list.join(";")),
            load_filaments: self.load_filaments.map(|list| list.join(";")),
            load_hub_ams: None,
            progress: false,
            allow_mix_temp: self.allow_mix_temp,
            project_actions: self.project_actions,
            allow_newer_file: self.allow_newer_file,
            output: self
                .outputdir
                .as_ref()
                .map(|directory| directory.join("plate_1.gcode")),
            selection: self.selection,
            export_stl: self.export_stl.then_some(true),
            export_stls: self.export_stls,
            repair: self.repair,
            convert_unit: self.convert_unit,
            outputdir: self.outputdir,
            min_save: self.min_save.then_some(1),
            load_slicedata: self.load_slicedata,
            export_slicedata: self.export_slicedata,
            actions: self.actions,
            print_overrides: self.print_overrides,
            inputs: self.inputs,
        }
    }
}
