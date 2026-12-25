mod admission;
mod booleans;
pub(crate) mod parse_errors;
mod points_groups;
mod preset_lists;
mod print_options;
mod project_actions;
pub(crate) mod saved_transform;
mod slice_args;
mod strings;

use clap::{
    ArgGroup, FromArgMatches, Parser, Subcommand,
    builder::{OsStringValueParser, TypedValueParser},
};
use std::path::PathBuf;

pub(crate) use booleans::action_bool;
pub(crate) use booleans::native_bool;
pub(crate) use project_actions::ProjectActionArgs;
pub(crate) use slice_args::SliceArgs;

pub(crate) fn parse() -> (Cli, bool, bool) {
    let matches = command_matches(print_options::command());
    let mut cli = Cli::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());
    // OrcaSlicer.cpp:8216-8217: resolve positional inputs in the invocation cwd
    // before actions, loading, or diagnostics inspect their paths.
    for input in &mut cli.direct.inputs {
        *input = crate::positional_warnings::resolve_input(input);
    }
    if let Some(Commands::Slice(args)) = &mut cli.command {
        for input in &mut args.inputs {
            *input = crate::positional_warnings::resolve_input(input);
        }
    }
    if cli.command.is_none() {
        cli.direct.datadir = cli
            .direct
            .datadir
            .filter(|path| !path.as_os_str().is_empty());
        preset_lists::resolve(&mut cli.direct, &matches);
    }
    cli.direct.print_overrides = print_options::resolve(&cli, &matches);
    if cli.command.is_none() {
        cli.direct.action_order = DirectSliceArgs::action_order(&matches);
    }
    saved_transform::resolve_route(&mut cli, &matches);
    if cli.command.is_none() {
        cli.direct.reject_metadata_mismatch();
    }
    crate::direct_stl::repetitions::resolve_route(&cli.direct);
    crate::direct_stl::clone_objects::resolve_route(&cli.direct);
    crate::direct_stl::filament_ids::resolve_route(&cli.direct);
    crate::direct_stl::skip_objects::resolve_route(&cli.direct);
    if cli.command.is_none()
        && cli.direct.inspect_mesh.is_none()
        && cli.direct.inspect_paint.is_none()
        && !cli.direct.info
        && cli.direct.needs_slice_destination()
    {
        // Keep clap's missing-argument diagnostic for the other direct slice routes.
        command_matches(
            print_options::command().mut_arg("selection", |arg| arg.requires("slice_destination")),
        );
    }
    crate::direct_stl::time_limit::resolve_actions(&mut cli.direct, &matches);
    // OrcaSlicer.cpp:1393,6426–6427: the strict pair is global; slicing is ordered.
    if !cli.direct.strict_enabled()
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
    let info_before_slice = matches
        .index_of("info")
        .zip(matches.index_of("selection"))
        .is_some_and(|(info, slice)| info < slice);
    cli.direct.export_3mf_before_slice = matches
        .index_of("export_3mf")
        .zip(matches.index_of("selection"))
        .is_some_and(|(export, slice)| export < slice);
    if cli.command.is_none() {
        cli.direct.export_stl_before_slice = matches
            .index_of("export_stl")
            .zip(matches.index_of("selection"))
            .is_some_and(|(export, slice)| export < slice);
        cli.direct.orient_after_assemble = orient_after_assemble(&matches);
    }
    if let Some(Commands::Slice(args)) = &mut cli.command
        && let Some(("slice", sub)) = matches.subcommand()
    {
        args.export_stl_before_slice = sub
            .index_of("export_stl")
            .zip(sub.index_of("selection"))
            .is_some_and(|(export, slice)| export < slice);
        args.orient_after_assemble = orient_after_assemble(sub);
    }
    (cli, export_before_slice, info_before_slice)
}

/// Transforms run in argument order, and `--assemble` replaces the objects that an earlier
/// `--orient` marked (`OrcaSlicer.cpp:4909-4936,4988-4996,8222-8226`).
fn orient_after_assemble(matches: &clap::ArgMatches) -> bool {
    matches
        .index_of("orient")
        .zip(matches.index_of("assemble"))
        .is_some_and(|(orient, assemble)| orient > assemble)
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
    arg_required_else_help = true,
    disable_help_flag = true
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
#[command(group(ArgGroup::new("model_export").args(["export_3mf", "export_stl", "export_stls"])))]
pub(crate) struct DirectSliceArgs {
    #[command(flatten)]
    pub(crate) diagnostics: crate::diagnostics::DiagnosticLog,
    /// Print this help and continue with the remaining actions.
    #[arg(long, short = 'h')]
    pub(crate) help: bool,
    /// Inspect loaded mesh geometry and emit the upstream JSON summary.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true", value_parser = native_bool)]
    pub(crate) inspect_mesh: Option<bool>,
    /// Inspect stored facet paint and emit the upstream JSON summary.
    #[arg(long = "inspect-paint", num_args = 0..=1, require_equals = true, default_missing_value = "true", value_parser = native_bool)]
    pub(crate) inspect_paint: Option<bool>,
    /// Output model info for loaded objects; later actions still run.
    #[arg(long)]
    pub(crate) info: bool,
    /// Slice all plates (0) or the given one-based plate number.
    #[arg(
        long = "slice",
        required_unless_present_any = ["export_settings", "export_3mf", "export_stl", "export_stls", "inspect_mesh", "inspect_paint", "info", "help", "strict", "load_slicedata"],
        allow_hyphen_values = true
    )]
    pub(crate) selection: Option<i32>,
    /// Repeat the model COUNT times. Counts at or below 1 leave it unchanged.
    #[arg(long, allow_hyphen_values = true, overrides_with = "repetitions",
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
    /// Data directory for slicing and export preset lookup.
    #[arg(long, allow_hyphen_values = true, value_parser = OsStringValueParser::new().map(PathBuf::from))]
    pub(crate) datadir: Option<PathBuf>,
    /// Export effective settings to FILE, or to stdout with '-'.
    #[arg(long, allow_hyphen_values = true, value_name = "FILE")]
    pub(crate) export_settings: Option<PathBuf>,
    /// Export a 3MF project, including completed plates when --slice is used.
    #[arg(long, allow_hyphen_values = true, value_name = "3MF")]
    pub(crate) export_3mf: Option<PathBuf>,
    /// Export positional STLs as binary STLs without slicing.
    #[arg(long, conflicts_with_all = ["export_settings", "export_stls"])]
    pub(crate) export_stl: bool,
    /// Directory to export per-plate slicing cache data after the G-code is written.
    #[arg(long, allow_hyphen_values = true, value_name = "DIRECTORY")]
    pub(crate) export_slicedata: Option<PathBuf>,
    /// Directory to load per-plate slicing cache data from before slicing.
    #[arg(long, allow_hyphen_values = true, value_name = "DIRECTORY")]
    pub(crate) load_slicedata: Option<PathBuf>,
    /// Collect positional models into a single assembly.
    #[arg(long)]
    pub(crate) assemble: bool,
    /// Load assembly plates from a JSON manifest.
    #[arg(long, allow_hyphen_values = true, value_name = "FILE")]
    pub(crate) load_assemble_list: Option<PathBuf>,
    /// Allow filaments with incompatible nozzle temperatures to be printed together.
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, require_equals = true,
        default_value = "false", default_missing_value = "true", value_parser = clap::builder::BoolishValueParser::new())]
    pub(crate) allow_mix_temp: bool,
    /// Export each loaded object as a binary STL under the given directory.
    #[arg(long, allow_hyphen_values = true, value_name = "DIRECTORY", conflicts_with_all = ["selection", "export_settings"])]
    pub(crate) export_stls: Option<PathBuf>,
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
    #[arg(long, allow_hyphen_values = true)]
    pub(crate) uptodate_settings: Option<String>,
    /// Flattened refresh files in project filament slot order, `;` separated.
    #[arg(long, allow_hyphen_values = true)]
    pub(crate) uptodate_filaments: Option<String>,
    /// Disable (0) or force (1) Auto Orient; other integers keep the initial decision for a direct STL.
    #[arg(long, allow_hyphen_values = true, value_parser = crate::direct_stl::orient::parse_mode)]
    pub(crate) orient: Option<u8>,
    /// Place a direct STL on the bed after transforms and arrangement.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "1",
        overrides_with = "ensure_on_bed", value_parser = native_bool)]
    pub(crate) ensure_on_bed: Option<bool>,
    /// Export a sliced 3MF without the model (SaveStrategy::SkipModel), as a print-job file.
    #[arg(long)]
    pub(crate) min_save: bool,
    /// Per-plate triangle limit for direct STL or saved project --slice 0 (0 means unlimited).
    #[arg(long, allow_hyphen_values = true)]
    pub(crate) mtcpp: Option<i32>,
    /// Maximum slicing time in seconds per direct STL plate (0 means unlimited).
    #[arg(long, allow_hyphen_values = true, requires = "selection",
        conflicts_with_all = ["export_3mf", "export_stl"])]
    pub(crate) mstpp: Vec<i32>,
    /// Directory for plate_<n>.gcode and the slice result.
    #[arg(long, allow_hyphen_values = true)]
    pub(crate) outputdir: Option<PathBuf>,
    /// Write slice progress as newline-delimited JSON to a Linux FIFO.
    #[arg(long, allow_hyphen_values = true)]
    #[cfg(target_os = "linux")]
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
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true", value_parser = native_bool)]
    pub(crate) strict: Option<bool>,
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
    #[arg(long, action = clap::ArgAction::Append, value_delimiter = ';', allow_hyphen_values = true)]
    pub(crate) load_settings: Option<Vec<String>>,
    #[arg(long, action = clap::ArgAction::Append, value_delimiter = ';', allow_hyphen_values = true)]
    pub(crate) load_filaments: Option<Vec<String>>,
    /// One signed filament slot per STL input. Positive slots are one-based.
    #[arg(long, value_delimiter = ',', allow_hyphen_values = true, requires = "selection",
        conflicts_with_all = ["export_3mf", "export_settings"])]
    pub(crate) load_filament_ids: Vec<i32>,
    /// One-based extruder assignments in filament order.
    #[arg(long, value_delimiter = ',', allow_hyphen_values = true)]
    pub(crate) filament_map: Option<Vec<i32>>,
    /// Nozzle group labels in filament order.
    #[arg(long, value_delimiter = ',', allow_hyphen_values = true)]
    pub(crate) filament_nozzle_map: Option<Vec<i32>>,
    /// Nozzle volume types in filament order.
    #[arg(long, value_delimiter = ',', allow_hyphen_values = true)]
    pub(crate) filament_volume_map: Option<Vec<i32>>,
    /// Comma-separated nozzle volume types in physical head order for project slicing.
    #[arg(long, allow_hyphen_values = true)]
    pub(crate) nozzle_volume_type: Option<String>,
    #[command(flatten)]
    pub(crate) project_actions: ProjectActionArgs,
    /// Fill empty --load-filaments entries with the first specified preset for STL slicing.
    #[arg(long)]
    pub(crate) load_defaultfila: bool,
    /// Model metadata names added into the exported 3MF (`OrcaSlicer.cpp:8070-8079`).
    #[arg(long, action = clap::ArgAction::Append, value_delimiter = ';', allow_hyphen_values = true)]
    pub(crate) metadata_name: Vec<String>,
    /// Model metadata values added into the exported 3MF, paired with `--metadata-name`.
    #[arg(long, action = clap::ArgAction::Append, value_delimiter = ';', allow_hyphen_values = true)]
    pub(crate) metadata_value: Vec<String>,
    /// MakerLab name recorded into the exported sliced 3MF (`OrcaSlicer.cpp:8062-8067`).
    #[arg(long, allow_hyphen_values = true, overrides_with = "makerlab_name")]
    pub(crate) makerlab_name: Option<String>,
    /// MakerLab version recorded into the exported sliced 3MF; assigned only under a non-empty `--makerlab-name`.
    #[arg(long, allow_hyphen_values = true, overrides_with = "makerlab_version")]
    pub(crate) makerlab_version: Option<String>,
    #[command(flatten)]
    pub(crate) arrange: crate::direct_stl::arrange::DirectArrangeArgs,
    #[command(flatten)]
    pub(crate) saved_transform: saved_transform::SavedTransformArgs,
    #[arg(skip)]
    pub(crate) print_overrides: ares_core::ConfigOverrides,
    #[arg(skip)]
    pub(crate) export_3mf_before_slice: bool,
    #[arg(skip)]
    pub(crate) export_stl_before_slice: bool,
    #[arg(skip)]
    pub(crate) orient_after_assemble: bool,
    #[arg(skip)]
    pub(crate) action_order: Vec<&'static str>,
    #[arg(required_unless_present_any = ["inspect_mesh", "inspect_paint", "info", "export_stl", "export_stls", "help", "strict", "load_assemble_list", "assemble"])]
    pub(crate) inputs: Vec<PathBuf>,
}

pub(crate) fn print_help() {
    let mut command = print_options::command();
    let _ = command.print_long_help();
}

fn command_matches(command: clap::Command) -> clap::ArgMatches {
    match command.try_get_matches() {
        Ok(matches) => matches,
        Err(error) => parse_errors::exit(error),
    }
}
