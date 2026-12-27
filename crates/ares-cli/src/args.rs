mod action_order;
mod admission;
mod cli_int_lists;
pub(crate) mod parse_errors;
mod points_groups;
mod preset_lists;
mod print_options;
mod project_actions;
pub(crate) mod saved_transform;
mod slice_args;
mod strings;

use clap::{
    FromArgMatches, Parser, Subcommand,
    builder::{OsStringValueParser, TypedValueParser},
};
use std::path::PathBuf;

pub(crate) use action_order::{Action, ActionOrder};
pub(crate) use cli_int_lists::{parse_cli_bool, parse_cli_float, parse_cli_int};
pub(crate) use project_actions::ProjectActionArgs;
pub(crate) use slice_args::SliceArgs;

/// Parsed comma-separated integer map with Native `getline` + `>> int`
/// semantics: trailing commas add no element, while leading/middle empty
/// elements are recorded for typed refusal (ARD-0128) rather than reading
/// uninitialised stack memory.
#[derive(Clone, Debug)]
pub(crate) struct CliIntMap {
    pub(crate) values: Vec<i32>,
    empty_element: bool,
}

impl std::str::FromStr for CliIntMap {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let mut values = Vec::new();
        for token in value.split_terminator(',') {
            if token.trim().is_empty() {
                return Ok(Self {
                    values: Vec::new(),
                    empty_element: true,
                });
            }
            values.push(ares_core::cli_int_vector_element(token)?);
        }
        Ok(Self {
            values,
            empty_element: false,
        })
    }
}

pub(crate) fn parse() -> Cli {
    let command = print_options::command();
    let argv: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let actions = ActionOrder::from_argv(&command, &argv);
    let matches = command_matches(command);
    let mut cli = Cli::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());
    // Config.cpp:1865-1906 keeps presence in the transform list even when the
    // boolean value is off; assemble and convert-unit run as transforms.
    let given = |name: &str| {
        let flag = format!("--{name}");
        argv.iter().skip(1).any(|arg| {
            let arg = arg.to_string_lossy();
            arg == flag || arg.starts_with(&format!("{flag}="))
        })
    };
    cli.direct.assemble |= given("assemble");
    cli.direct.convert_unit |= given("convert-unit");
    cli.direct.actions = actions;
    cli.direct.resolve_int_lists();
    // OrcaSlicer.cpp:8216-8217: resolve positional inputs in the invocation cwd
    // before actions, loading, or diagnostics inspect their paths.
    for input in &mut cli.direct.inputs {
        *input = crate::positional_warnings::resolve_input(input);
    }
    if let Some(Commands::Slice(args)) = &mut cli.command {
        args.resolve_int_lists();
        for input in &mut args.inputs {
            *input = crate::positional_warnings::resolve_input(input);
        }
        args.actions = cli.direct.actions.clone();
    }
    if cli.command.is_none() {
        if let Some(failure) = cli.direct.early_admission_failure() {
            failure.report(
                #[cfg(target_os = "linux")]
                cli.direct.strict_enabled(),
            );
        }
        cli.direct.datadir = cli
            .direct
            .datadir
            .filter(|path| !path.as_os_str().is_empty());
        preset_lists::resolve(&mut cli.direct, &matches);
    }
    cli.direct.print_overrides = print_options::resolve(&cli, &matches);
    saved_transform::resolve_route(&mut cli, &matches);
    crate::direct_stl::clone_objects::resolve_route(&cli.direct);
    crate::direct_stl::filament_ids::resolve_route(&cli.direct);
    crate::direct_stl::skip_objects::resolve_route(&cli.direct);
    crate::direct_stl::time_limit::resolve_actions(&mut cli.direct);
    cli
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

impl Cli {
    pub(crate) fn filament_map_refusal(&self) -> Option<String> {
        let pairs = [
            ("filament_map", self.direct.filament_map.as_deref()),
            (
                "filament_nozzle_map",
                self.direct.filament_nozzle_map.as_deref(),
            ),
            (
                "filament_volume_map",
                self.direct.filament_volume_map.as_deref(),
            ),
        ];
        for (key, map) in pairs
            .into_iter()
            .flat_map(|(key, maps)| maps.into_iter().flatten().map(move |map| (key, map)))
        {
            if map.empty_element {
                return Some(format!(
                    "option {key} has an empty numeric element; Native reads an uninitialized value (undefined behaviour)"
                ));
            }
            if map.values.contains(&i32::MAX) {
                return Some(ares_core::nil_sentinel_serialization_error(Some(key)));
            }
        }
        None
    }
}

#[derive(Subcommand)]
pub(crate) enum Commands {
    Slice(Box<SliceArgs>),
    AresSliceSession(crate::resident_slice::Args),
}

#[derive(clap::Args)]
pub(crate) struct DirectSliceArgs {
    #[command(flatten)]
    pub(crate) diagnostics: crate::diagnostics::DiagnosticLog,
    /// Print this help and continue with the remaining actions.
    #[arg(long, short = 'h', action = clap::ArgAction::Set, num_args = 0..=1, require_equals = true, default_value_t = false, default_missing_value = "1", value_parser = parse_cli_bool)]
    pub(crate) help: bool,
    /// Output model info for loaded objects; later actions still run.
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, require_equals = true, default_value_t = false, default_missing_value = "1", value_parser = parse_cli_bool)]
    pub(crate) info: bool,
    /// Inspect loaded mesh geometry and emit the upstream JSON summary.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true", value_parser = parse_cli_bool)]
    pub(crate) inspect_mesh: Option<bool>,
    /// Inspect stored facet paint and emit the upstream JSON summary.
    #[arg(long = "inspect-paint", num_args = 0..=1, require_equals = true, default_missing_value = "true", value_parser = parse_cli_bool)]
    pub(crate) inspect_paint: Option<bool>,
    /// Slice all plates (0) or the given one-based plate number.
    #[arg(long = "slice", allow_hyphen_values = true, value_parser = parse_cli_int)]
    pub(crate) selection: Option<i32>,
    /// Repeat the model COUNT times. Counts at or below 1 leave it unchanged.
    #[arg(long, allow_hyphen_values = true, overrides_with = "repetitions", value_parser = parse_cli_int)]
    pub(crate) repetitions: Option<i32>,
    /// Skip direct STL instances matching these loaded object IDs.
    #[arg(long = "skip-objects", allow_hyphen_values = true)]
    skip_objects_raw: Vec<String>,
    #[arg(skip)]
    pub(crate) skip_objects: Vec<i32>,
    /// One signed object count per STL input for direct slicing.
    #[arg(long = "clone-objects", allow_hyphen_values = true)]
    clone_objects_raw: Vec<String>,
    #[arg(skip)]
    pub(crate) clone_objects: Vec<i32>,
    /// Data directory for slicing and export preset lookup.
    #[arg(long, allow_hyphen_values = true, value_parser = OsStringValueParser::new().map(PathBuf::from))]
    pub(crate) datadir: Option<PathBuf>,
    /// Export effective settings to FILE, or to stdout with '-'.
    #[arg(long, allow_hyphen_values = true, value_name = "FILE")]
    pub(crate) export_settings: Option<PathBuf>,
    #[arg(skip)]
    pub(crate) export_settings_after_slice: bool,
    /// Export a 3MF project, including completed plates when --slice is used.
    #[arg(long, allow_hyphen_values = true, value_name = "3MF")]
    pub(crate) export_3mf: Option<PathBuf>,
    /// Export positional STLs as binary STLs without slicing.
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, require_equals = true, default_value_t = false, default_missing_value = "1", value_parser = parse_cli_bool)]
    pub(crate) export_stl: bool,
    /// Directory to export per-plate slicing cache data after the G-code is written.
    #[arg(long, allow_hyphen_values = true, value_name = "DIRECTORY")]
    pub(crate) export_slicedata: Option<PathBuf>,
    /// Directory to load per-plate slicing cache data from before slicing.
    #[arg(long, allow_hyphen_values = true, value_name = "DIRECTORY")]
    pub(crate) load_slicedata: Option<PathBuf>,
    /// Collect positional models into a single assembly.
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, require_equals = true, default_value_t = false, default_missing_value = "1", value_parser = parse_cli_bool)]
    pub(crate) assemble: bool,
    /// Load assembly plates from a JSON manifest.
    #[arg(long, allow_hyphen_values = true, value_name = "FILE")]
    pub(crate) load_assemble_list: Option<PathBuf>,
    /// Allow filaments with incompatible nozzle temperatures to be printed together.
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, require_equals = true,
        default_value = "false", default_missing_value = "true", value_parser = parse_cli_bool)]
    pub(crate) allow_mix_temp: bool,
    /// Export each loaded object as a binary STL under the given directory.
    #[arg(long, allow_hyphen_values = true, value_name = "DIRECTORY")]
    pub(crate) export_stls: Option<PathBuf>,
    /// Load a saved 3MF whose producer version is newer than this CLI.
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
    /// Refresh unlisted project values from the retained system presets.
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, require_equals = true, default_value_t = false, default_missing_value = "1", value_parser = parse_cli_bool)]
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
        overrides_with = "ensure_on_bed", value_parser = parse_cli_bool)]
    pub(crate) ensure_on_bed: Option<bool>,
    /// Export a sliced 3MF without the model (SaveStrategy::SkipModel), as a print-job file.
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, require_equals = true, default_value_t = false, default_missing_value = "1", value_parser = parse_cli_bool)]
    pub(crate) min_save: bool,
    /// Per-plate triangle limit for direct STL or saved project --slice 0 (0 means unlimited).
    #[arg(long, allow_hyphen_values = true, value_parser = parse_cli_int)]
    pub(crate) mtcpp: Option<i32>,
    /// Maximum slicing time in seconds per direct STL plate (0 means unlimited).
    #[arg(long, allow_hyphen_values = true, value_parser = parse_cli_int)]
    pub(crate) mstpp: Vec<i32>,
    /// Directory for plate_<n>.gcode and the slice result.
    #[arg(long, allow_hyphen_values = true)]
    pub(crate) outputdir: Option<PathBuf>,
    /// Write slice progress as newline-delimited JSON to a Linux FIFO.
    #[arg(long, allow_hyphen_values = true)]
    #[cfg(target_os = "linux")]
    pub(crate) pipe: Option<PathBuf>,
    /// Write a statistics JSON sidecar for each sliced plate.
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, require_equals = true, default_value_t = false, default_missing_value = "1", value_parser = parse_cli_bool)]
    pub(crate) export_statistics: bool,
    /// Infer meters or inches for a single STL and convert to millimeters.
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, require_equals = true, default_value_t = false, default_missing_value = "1", value_parser = parse_cli_bool)]
    pub(crate) convert_unit: bool,
    #[command(flatten)]
    pub(crate) ground: crate::direct_stl::DirectGroundArgs,
    /// Refuse to export a slice with a noncritical slicing warning.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true", value_parser = parse_cli_bool)]
    pub(crate) strict: Option<bool>,
    #[arg(long, hide = true, num_args = 0..=1, require_equals = true,
        default_missing_value = "true", value_parser = parse_cli_bool)]
    pub(crate) no_check: Option<bool>,
    /// Preserve an enabled prime tower after single-preset remapping in Smooth mode.
    #[arg(
        long,
        action = clap::ArgAction::Set,
        num_args = 0..=1,
        require_equals = true,
        default_value = "0",
        default_missing_value = "1",
        overrides_with = "enable_timelapse",
        value_parser = parse_cli_bool
    )]
    pub(crate) enable_timelapse: bool,
    /// Repair meshes in the transform phase before slicing.
    #[arg(long, num_args = 0..=1, require_equals = true, default_missing_value = "true", value_parser = parse_cli_bool)]
    pub(crate) repair: Option<bool>,
    // Config.cpp:1864–1894 appends the decoded list from each occurrence.
    #[arg(long, action = clap::ArgAction::Append, value_delimiter = ';', allow_hyphen_values = true)]
    pub(crate) load_settings: Option<Vec<String>>,
    #[arg(long, action = clap::ArgAction::Append, value_delimiter = ';', allow_hyphen_values = true)]
    pub(crate) load_filaments: Option<Vec<String>>,
    /// One signed filament slot per STL input. Positive slots are one-based.
    #[arg(long = "load-filament-ids", allow_hyphen_values = true)]
    load_filament_ids_raw: Vec<String>,
    #[arg(skip)]
    pub(crate) load_filament_ids: Vec<i32>,
    /// One-based extruder assignments in filament order.
    #[arg(long, action = clap::ArgAction::Append, allow_hyphen_values = true)]
    pub(crate) filament_map: Option<Vec<CliIntMap>>,
    /// Nozzle group labels in filament order.
    #[arg(long, action = clap::ArgAction::Append, allow_hyphen_values = true)]
    pub(crate) filament_nozzle_map: Option<Vec<CliIntMap>>,
    /// Nozzle volume types in filament order.
    #[arg(long, action = clap::ArgAction::Append, allow_hyphen_values = true)]
    pub(crate) filament_volume_map: Option<Vec<CliIntMap>>,
    /// Comma-separated nozzle volume types in physical head order for project slicing.
    #[arg(
        long,
        action = clap::ArgAction::Append,
        allow_hyphen_values = true,
        value_parser = print_options::parse_nozzle_volume_type
    )]
    pub(crate) nozzle_volume_type: Option<Vec<String>>,
    #[command(flatten)]
    pub(crate) project_actions: ProjectActionArgs,
    /// Fill empty --load-filaments entries with the first specified preset for STL slicing.
    #[arg(long, action = clap::ArgAction::Set, num_args = 0..=1, require_equals = true, default_value_t = false, default_missing_value = "1", value_parser = parse_cli_bool)]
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
    pub(crate) actions: ActionOrder,
    #[arg(skip)]
    pub(crate) orient_after_assemble: bool,
    #[arg(required_unless_present_any = ["inspect_mesh", "inspect_paint", "info", "export_stl", "export_stls", "help", "strict", "load_assemble_list", "assemble"])]
    pub(crate) inputs: Vec<PathBuf>,
}

impl DirectSliceArgs {
    /// `--orient 1` only applies to an assembled object when placed after `--assemble`
    /// (`OrcaSlicer.cpp:4909-4936,4988-4996,8221-8226`).
    pub(crate) fn effective_orient(&self) -> bool {
        self.orient == Some(1) && (!self.assemble || self.orient_after_assemble)
    }

    /// Whether any `CLITransformConfigDef` option (`PrintConfig.cpp:12896-13044`)
    /// was supplied on the command line (`OrcaSlicer.cpp:1717-1722,8221-8226`).
    pub(crate) fn has_cli_transform(&self) -> bool {
        self.arrange.requested()
            || self.repetitions.is_some()
            || self.ensure_on_bed == Some(true)
            || self.assemble
            || self.convert_unit
            || self.orient.is_some()
            || self.repair == Some(true)
            || self.saved_transform.any_specified()
            || self.ground.any_specified()
    }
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
