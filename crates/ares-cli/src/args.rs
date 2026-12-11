mod booleans;
mod preset_lists;
mod print_options;
mod project_actions;
pub(crate) mod saved_transform;

use clap::{ArgGroup, FromArgMatches, Parser, Subcommand};
use std::path::{Path, PathBuf};

pub(crate) use booleans::action_bool;
use booleans::native_bool;
pub(crate) use project_actions::ProjectActionArgs;

pub(crate) fn parse() -> (Cli, bool) {
    let matches = print_options::command().get_matches();
    let mut cli = Cli::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());
    if cli.command.is_none() {
        preset_lists::resolve(&mut cli.direct, &matches);
    }
    cli.direct.print_overrides = print_options::resolve(&cli, &matches);
    saved_transform::resolve_route(&mut cli, &matches);
    crate::direct_stl::repetitions::resolve_route(&cli.direct);
    crate::direct_stl::clone_objects::resolve_route(&cli.direct);
    crate::direct_stl::filament_ids::resolve_route(&cli.direct);
    crate::direct_stl::skip_objects::resolve_route(&cli.direct);
    if cli.command.is_none()
        && !cli.direct.inspect_mesh
        && cli.direct.inspect_paint.is_none()
        && cli.direct.needs_slice_destination()
    {
        // Keep clap's missing-argument diagnostic for the other direct slice routes.
        print_options::command()
            .mut_arg("selection", |arg| arg.requires("slice_destination"))
            .get_matches();
    }
    crate::direct_stl::time_limit::resolve_actions(&mut cli.direct, &matches);
    // OrcaSlicer.cpp:1393,6426–6427: the strict pair is global; slicing is ordered.
    if !cli.direct.strict
        && matches
            .index_of("no_check")
            .zip(matches.index_of("selection"))
            .is_some_and(|(check, slice)| check > slice)
    {
        cli.direct.no_check = false;
    }
    // OrcaSlicer.cpp:6297,8220–8226: actions run in argument order.
    let export_before_slice = matches
        .index_of("export_settings")
        .zip(matches.index_of("selection"))
        .is_some_and(|(export, slice)| export < slice);
    (cli, export_before_slice)
}

pub(crate) fn require_single_input(inputs: &[PathBuf]) {
    if inputs.len() != 1 {
        clap::Error::raw(
            if inputs.is_empty() {
                clap::error::ErrorKind::MissingRequiredArgument
            } else {
                clap::error::ErrorKind::UnknownArgument
            },
            "slicing requires exactly one input model",
        )
        .exit();
    }
}

#[derive(Parser)]
#[command(
    name = "ares",
    args_conflicts_with_subcommands = true,
    subcommand_negates_reqs = true,
    arg_required_else_help = true
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Option<Commands>,
    #[command(flatten)]
    pub(crate) direct: DirectSliceArgs,
}

#[derive(Subcommand)]
pub(crate) enum Commands {
    Slice(Box<SliceArgs>),
    AresSliceSession(crate::resident_slice::Args),
}

#[derive(clap::Args)]
#[command(group(ArgGroup::new("slice_destination").args(["outputdir", "export_3mf"]).multiple(true)))]
#[command(group(ArgGroup::new("model_export").args(["export_3mf", "export_stl"])))]
pub(crate) struct DirectSliceArgs {
    #[command(flatten)]
    pub(crate) diagnostics: crate::diagnostics::DiagnosticLog,
    /// Inspect loaded mesh geometry and emit the upstream JSON summary.
    #[arg(long)]
    pub(crate) inspect_mesh: bool,
    /// Inspect stored facet paint and emit the upstream JSON summary.
    #[arg(long = "inspect-paint", num_args = 0..=1, require_equals = true, default_missing_value = "true", value_parser = native_bool)]
    pub(crate) inspect_paint: Option<bool>,
    /// Slice all plates (0) or the given one-based plate number.
    #[arg(
        long = "slice",
        required_unless_present_any = ["export_settings", "export_3mf", "export_stl", "inspect_mesh", "inspect_paint"],
        allow_negative_numbers = true
    )]
    pub(crate) selection: Option<i32>,
    /// Repeat the model COUNT times. Counts at or below 1 leave it unchanged.
    #[arg(long, allow_negative_numbers = true, overrides_with = "repetitions",
        requires = "selection", conflicts_with_all = ["export_3mf", "export_settings"])]
    pub(crate) repetitions: Option<i32>,
    /// Skip direct STL instances matching these loaded object IDs.
    #[arg(long, value_delimiter = ',', allow_hyphen_values = true, requires = "selection",
        conflicts_with_all = ["export_3mf", "export_settings"])]
    pub(crate) skip_objects: Vec<i32>,
    /// One signed object count per STL input for direct slicing.
    #[arg(long, value_delimiter = ',', allow_hyphen_values = true, requires = "selection",
        conflicts_with_all = ["export_3mf", "export_settings"])]
    pub(crate) clone_objects: Vec<i32>,
    /// Data directory for saved 3MF project slicing.
    #[arg(long, requires = "selection")]
    pub(crate) datadir: Option<PathBuf>,
    /// Export effective settings to FILE, or to stdout with '-'.
    #[arg(long, value_name = "FILE")]
    pub(crate) export_settings: Option<PathBuf>,
    /// Export a 3MF project, including completed plates when --slice is used.
    #[arg(long, value_name = "3MF", conflicts_with = "export_settings")]
    pub(crate) export_3mf: Option<PathBuf>,
    /// Export one positional STL as a binary STL without slicing.
    #[arg(long, conflicts_with_all = ["selection", "export_settings"])]
    pub(crate) export_stl: bool,
    /// Load a saved 3MF whose producer version is newer than this CLI.
    #[arg(
        long,
        action = clap::ArgAction::Set,
        num_args = 0..=1,
        require_equals = true,
        default_missing_value = "true",
        default_value_t = false,
        value_parser = clap::builder::BoolishValueParser::new(),
    )]
    pub(crate) allow_newer_file: bool,
    /// Refresh unlisted project values from the retained system presets.
    #[arg(long)]
    pub(crate) uptodate: bool,
    /// Flattened machine/process refresh files, `;` separated.
    #[arg(long)]
    pub(crate) uptodate_settings: Option<String>,
    /// Flattened refresh files in project filament slot order, `;` separated.
    #[arg(long)]
    pub(crate) uptodate_filaments: Option<String>,
    /// Disable (0) or force (1) Auto Orient; other integers keep the initial decision for a direct STL.
    #[arg(long, allow_negative_numbers = true, value_parser = crate::direct_stl::orient::parse_mode)]
    pub(crate) orient: Option<u8>,
    /// Place a direct STL on the bed after transforms and arrangement.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "1",
        overrides_with = "ensure_on_bed", value_parser = native_bool)]
    pub(crate) ensure_on_bed: Option<bool>,
    /// Export a sliced 3MF without the model (SaveStrategy::SkipModel), as a print-job file.
    #[arg(long, requires = "export_3mf")]
    pub(crate) min_save: bool,
    /// Per-plate triangle limit for direct STL or saved project --slice 0 (0 means unlimited).
    #[arg(long, allow_negative_numbers = true)]
    pub(crate) mtcpp: Option<i32>,
    /// Maximum slicing time in seconds per direct STL plate (0 means unlimited).
    #[arg(long, allow_negative_numbers = true, requires = "selection",
        conflicts_with_all = ["export_3mf", "export_stl"])]
    pub(crate) mstpp: Vec<i32>,
    /// Directory for plate_<n>.gcode and the slice result.
    #[arg(long)]
    pub(crate) outputdir: Option<PathBuf>,
    /// Write slice progress as newline-delimited JSON to a Linux FIFO.
    #[cfg(target_os = "linux")]
    #[arg(long, requires = "selection", conflicts_with_all = ["inspect_mesh", "inspect_paint", "export_3mf", "export_settings", "export_stl"])]
    pub(crate) pipe: Option<PathBuf>,
    /// Write a statistics JSON sidecar for each sliced plate.
    #[arg(long)]
    pub(crate) export_statistics: bool,
    /// Infer meters or inches for a single STL and convert to millimeters.
    #[arg(long)]
    pub(crate) convert_unit: bool,
    #[command(flatten)]
    pub(crate) ground: crate::direct_stl::DirectGroundArgs,
    /// Refuse to export a slice with a noncritical slicing warning.
    #[arg(long)]
    pub(crate) strict: bool,
    #[arg(long, hide = true)]
    pub(crate) no_check: bool,
    /// Preserve an enabled prime tower after single-preset remapping in Smooth mode.
    #[arg(
        long,
        action = clap::ArgAction::Set,
        num_args = 0..=1,
        require_equals = true,
        default_value = "0",
        default_missing_value = "1",
        overrides_with = "enable_timelapse",
        value_parser = action_bool
    )]
    pub(crate) enable_timelapse: bool,
    /// Repair meshes in the transform phase before slicing.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true", value_parser = native_bool)]
    pub(crate) repair: Option<bool>,
    // Config.cpp:1864–1894 appends the decoded list from each occurrence.
    #[arg(long, action = clap::ArgAction::Append, value_delimiter = ';')]
    pub(crate) load_settings: Option<Vec<String>>,
    #[arg(long, action = clap::ArgAction::Append, value_delimiter = ';')]
    pub(crate) load_filaments: Option<Vec<String>>,
    /// One signed filament slot per STL input. Positive slots are one-based.
    #[arg(long, value_delimiter = ',', allow_hyphen_values = true, requires = "selection",
        conflicts_with_all = ["export_3mf", "export_settings"])]
    pub(crate) load_filament_ids: Vec<i32>,
    /// One-based extruder assignments in filament order.
    #[arg(long, value_delimiter = ',', allow_hyphen_values = true)]
    pub(crate) filament_map: Option<Vec<i32>>,
    /// Nozzle group labels in filament order.
    #[arg(long, value_delimiter = ',')]
    pub(crate) filament_nozzle_map: Option<Vec<i32>>,
    /// Nozzle volume types in filament order.
    #[arg(long, value_delimiter = ',')]
    pub(crate) filament_volume_map: Option<Vec<i32>>,
    /// Comma-separated nozzle volume types in physical head order for project slicing.
    #[arg(long)]
    pub(crate) nozzle_volume_type: Option<String>,
    #[command(flatten)]
    pub(crate) project_actions: ProjectActionArgs,
    /// Fill empty --load-filaments entries with the first specified preset for STL slicing.
    #[arg(long)]
    pub(crate) load_defaultfila: bool,
    #[command(flatten)]
    pub(crate) arrange: crate::direct_stl::arrange::DirectArrangeArgs,
    #[command(flatten)]
    pub(crate) saved_transform: saved_transform::SavedTransformArgs,
    #[arg(skip)]
    pub(crate) print_overrides: ares_core::ConfigOverrides,
    #[arg(required_unless_present_any = ["inspect_mesh", "inspect_paint"])]
    pub(crate) inputs: Vec<PathBuf>,
}

#[derive(Parser)]
#[command(group(
    ArgGroup::new("action")
        .args(["selection", "export_stl", "export_stls"])
        .multiple(true)
))]
#[command(group(
    ArgGroup::new("export_action")
        .args(["export_stl", "export_stls"])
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
    #[arg(long)]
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
    #[arg(long, allow_hyphen_values = true)]
    pub(crate) orient: Option<i32>,
    /// Collect the positional models' volumes into a single assembly
    #[arg(long)]
    pub(crate) assemble: bool,
    /// Load assembly plates from a JSON manifest
    #[arg(long)]
    pub(crate) load_assemble_list: Option<PathBuf>,
    #[arg(long, hide = true, num_args = 0..=1, default_missing_value = "")]
    pub(crate) assemble_list: Option<String>,
    /// Retain assembly placement (0) or arrange positional STL parts (1, with --slice 0 and --outputdir).
    #[arg(long, allow_hyphen_values = true)]
    pub(crate) arrange: Option<i32>,
    /// Allow rotation when arranging assembly inputs.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true",
        default_value_t = false, action = clap::ArgAction::Set, overrides_with = "allow_rotations",
        value_parser = action_bool)]
    pub(crate) allow_rotations: bool,
    /// Override Y-axis alignment when arranging assembly inputs.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true",
        action = clap::ArgAction::Set, overrides_with = "align_to_y_axis", value_parser = action_bool)]
    pub(crate) align_to_y_axis: Option<bool>,
    /// Allow different filament colors on one plate when arranging assembly inputs.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true",
        action = clap::ArgAction::Set, overrides_with = "allow_multicolor_oneplate", value_parser = action_bool)]
    pub(crate) allow_multicolor_oneplate: Option<bool>,
    /// Avoid the Bambu first-layer extrusion calibration region when arranging assembly lists.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true",
        default_value_t = false, action = clap::ArgAction::Set,
        overrides_with = "avoid_extrusion_cali_region", value_parser = action_bool)]
    pub(crate) avoid_extrusion_cali_region: bool,
    #[arg(long, value_delimiter = ',', allow_hyphen_values = true)]
    pub(crate) clone_objects: Vec<i32>,
    #[arg(long, value_delimiter = ',', allow_hyphen_values = true)]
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
        default_value = "false", default_missing_value = "true", value_parser = clap::builder::BoolishValueParser::new())]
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
        value_parser = clap::builder::BoolishValueParser::new(),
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
    #[arg(long = "slice", allow_negative_numbers = true, conflicts_with_all = ["output", "plate", "dump_moves"])]
    pub(crate) selection: Option<i32>,
    /// Write one binary STL per object under the stl output subdirectory.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true", value_parser = native_bool)]
    pub(crate) export_stl: Option<bool>,
    /// Write one binary STL per object under the supplied directory.
    #[arg(long, value_name = "DIRECTORY")]
    pub(crate) export_stls: Option<PathBuf>,
    /// Apply exact mesh cleanup before STL export.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true", value_parser = native_bool)]
    pub(crate) repair: Option<bool>,
    /// Write plate_<n>.gcode in this directory for the --slice action or an export action.
    #[arg(long, requires = "action")]
    pub(crate) outputdir: Option<PathBuf>,
    #[arg(long)]
    pub(crate) min_save: Option<u32>,
    #[arg(long, requires = "export_action")]
    pub(crate) load_slicedata: Option<PathBuf>,
    #[arg(long, requires = "export_action")]
    pub(crate) export_slicedata: Option<PathBuf>,
    #[arg(value_name = "INPUT")]
    pub(crate) inputs: Vec<PathBuf>,
}

impl SliceArgs {
    pub(crate) fn input(&self) -> &Path {
        &self.inputs[0]
    }

    pub(crate) fn output(&self) -> &std::path::Path {
        self.output
            .as_deref()
            .unwrap_or_else(|| std::path::Path::new(""))
    }
}
