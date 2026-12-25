mod args;
mod assembly;
mod cli_actions;
mod cli_info;
mod compatible_machine;
mod custom_gcodes;
mod data_dir;
mod diagnostics;
mod direct_project;
mod direct_stl;
mod downward;
mod export_3mf;
mod export_stl;
mod failure;
mod first_3mf;
mod gcode_file_sink;
mod hub_ams;
mod inspect_load;
mod installed_resources;
mod load_settings;
mod mesh_inspect;
mod moves_csv;
mod native_refresh;
mod orientation;
mod paint_inspect;
mod plugin;
mod positional_warnings;
mod preset_sources;
#[cfg(target_os = "linux")]
mod progress_pipe;
mod project_checks;
mod project_presets;
mod resident_slice;
#[cfg(target_os = "linux")]
mod result_json;
mod settings_export;
mod slice_cache;
mod slice_command;
mod slice_order;
mod slice_plates;
mod statistics;
mod strict_only;
use args::{Action, Commands, SliceArgs};
use failure::{CliFailure, slice_error_to_failure, substitution_warnings};
use positional_warnings::PositionalWarnings;

pub(crate) use project_checks::{
    check_positional_project_version, ensure_cad_bytes_match, input_extension, is_cad_extension,
    split_native_list, substitutions, unsupported_model_format,
};
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let mut cli = args::parse();
    if cli.command.is_none() && cli.direct.selection.is_none() {
        data_dir::ensure(cli.direct.datadir.as_deref());
    }
    if cli.command.is_none()
        && let Some(failure) = cli.direct.early_admission_failure()
    {
        failure.report(
            #[cfg(target_os = "linux")]
            cli.direct.strict_enabled(),
        );
    }
    let help = cli.command.is_none() && cli.direct.help;
    let help_between = cli.direct.actions.help_between_info_and_slice();
    let help_before_info = match (
        cli.direct.actions.position(Action::Help),
        cli.direct.actions.position(Action::Info),
    ) {
        (Some(help), Some(info)) => help < info,
        (Some(_), None) => true,
        _ => false,
    };
    let help_after_slice = cli
        .direct
        .actions
        .position(Action::Slice)
        .is_some_and(|slice| {
            cli.direct
                .actions
                .position(Action::Help)
                .is_some_and(|help| slice < help)
        });
    let defer_help = help
        && (help_after_slice
            || (cli.direct.info && !help_before_info && !help_between)
            || (cli.direct.selection.is_none()
                && direct_stl::repetitions::active(cli.direct.repetitions)));
    if help && !help_between && !defer_help {
        args::print_help();
    }
    #[cfg(target_os = "linux")]
    let strict_mode = cli.direct.strict_enabled();
    if let Some(message) = cli.filament_map_refusal() {
        CliFailure::refusal(message).report(
            #[cfg(target_os = "linux")]
            strict_mode,
        );
    }
    let mut warnings = PositionalWarnings::default();
    let preflight = match &cli.command {
        Some(Commands::Slice(args)) if args.plugin.requested() && !plugin::supports(args) => {
            Ok(first_3mf::Admission::none())
        }
        Some(Commands::Slice(args)) => first_3mf::admit_slice(args),
        Some(Commands::AresSliceSession(_)) => Ok(first_3mf::Admission::none()),
        None => {
            if let Some(destination) = cli.direct.export_settings.as_deref() {
                let report = cli
                    .direct
                    .outputdir
                    .as_deref()
                    .unwrap_or_else(|| std::path::Path::new("."))
                    .join("result.json");
                direct_stl::export_settings::reject_stdout_conflicts(
                    destination,
                    &cli.direct,
                    &report,
                )
                .and_then(|()| first_3mf::admit_direct(&mut cli.direct))
            } else {
                first_3mf::admit_direct(&mut cli.direct)
            }
        }
    };
    let result = match preflight {
        Err(failure) => Err(failure),
        Ok(mut admission) => match cli.command {
            Some(Commands::Slice(args)) if args.plugin.requested() && !plugin::supports(&args) => {
                Err(plugin::unsupported_route().into())
            }
            Some(Commands::Slice(args)) => {
                cli_actions::run_slice_command(&args, &mut warnings, &mut admission).await
            }
            Some(Commands::AresSliceSession(args)) => resident_slice::run(args).await,
            None if cli.direct.export_stl && cli.direct.selection.is_some() => {
                cli_actions::run_direct_export_stl_slice(
                    &mut cli.direct,
                    &mut warnings,
                    &mut admission,
                )
                .await
            }
            None if cli.direct.export_stl || cli.direct.export_stls.is_some() => {
                cli_info::run_export_stl_with_info(&mut cli.direct, &mut warnings, &mut admission)
            }
            None if cli.direct.inspect_mesh.is_some() => {
                mesh_inspect::run(cli.direct, &mut admission)
            }
            None if cli.direct.inspect_paint.is_some() => {
                paint_inspect::run(cli.direct, &mut admission)
            }
            None if cli.direct.strict_only_route() => {
                strict_only::run(&mut cli.direct, &mut admission)
            }
            None => cli_info::dispatch_none(cli.direct, &mut warnings, &mut admission).await,
        },
    };
    if result.is_ok() && defer_help {
        args::print_help();
    }
    if let Err(failure) = result {
        #[cfg(target_os = "linux")]
        let failure = warnings.attach(failure, strict_mode);
        failure.report(
            #[cfg(target_os = "linux")]
            strict_mode,
        );
    }
}

/// The end of a successful 3MF slice: the load's substitution report on stderr
/// (`cli_report_config_substitutions`, `OrcaSlicer.cpp:520-534`) and, on Linux, the success
/// result.json.
fn report_success(
    file: &str,
    substitutions: Vec<ares_core::ConfigSubstitution>,
    #[cfg(target_os = "linux")] result: result_json::Success<'_>,
) {
    eprint!("{}", substitution_warnings(file, &substitutions));
    #[cfg(target_os = "linux")]
    result.write(result_json::substitution_records(file, substitutions).collect());
}
