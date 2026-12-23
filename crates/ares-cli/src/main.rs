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
mod gcode_file_sink;
mod hub_ams;
mod inspect_load;
mod installed_resources;
mod load_settings;
mod mesh_inspect;
mod moves_csv;
mod native_refresh;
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
mod slice_plates;
mod statistics;
use std::{fs, io};

use args::{Commands, SliceArgs, require_single_input};
use failure::{CliFailure, slice_error_to_failure, substitution_warnings};
use positional_warnings::PositionalWarnings;

pub(crate) use project_checks::{
    check_positional_project_version, ensure_cad_bytes_match, ensure_supported_input,
    input_extension, is_cad_extension, split_native_list, substitutions, unsupported_model_format,
};
#[tokio::main(flavor = "current_thread")]
async fn main() {
    let (mut cli, export_before_slice, info_before_slice) = args::parse();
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
    if cli.command.is_none() && cli.direct.help {
        args::print_help();
    }
    #[cfg(target_os = "linux")]
    let strict_mode = cli.direct.strict_enabled();
    let mut warnings = PositionalWarnings::default();
    let result = match cli.command {
        Some(Commands::Slice(args)) if args.plugin.requested() && !plugin::supports(&args) => {
            Err(plugin::unsupported_route().into())
        }
        Some(Commands::Slice(args)) => cli_actions::run_slice_command(&args, &mut warnings).await,
        Some(Commands::AresSliceSession(args)) => resident_slice::run(args).await,
        None if cli.direct.export_stl && cli.direct.selection.is_some() => {
            cli_actions::run_direct_export_stl_slice(
                &mut cli.direct,
                (export_before_slice, info_before_slice),
                &mut warnings,
            )
            .await
        }
        None if cli.direct.export_stl || cli.direct.export_stls.is_some() => {
            cli_info::run_export_stl_with_info(&mut cli.direct)
        }
        None if cli.direct.inspect_mesh.is_some() => mesh_inspect::run(cli.direct),
        None if cli.direct.inspect_paint.is_some() => paint_inspect::run(cli.direct),
        None if cli.direct.strict_only_route() => run_strict_only(&mut cli.direct),
        None => {
            cli_info::dispatch_none(
                cli.direct,
                (export_before_slice, info_before_slice),
                &mut warnings,
            )
            .await
        }
    };
    if let Err(failure) = result {
        #[cfg(target_os = "linux")]
        let failure = warnings.attach(failure, strict_mode);
        failure.report(
            #[cfg(target_os = "linux")]
            strict_mode,
        );
    }
}

fn run_strict_only(args: &mut args::DirectSliceArgs) -> Result<(), CliFailure> {
    let output = args.outputdir.clone().unwrap_or_default();
    let report = output.join("result.json");
    #[cfg(not(target_os = "linux"))]
    let _ = &report;
    if !args.inputs.is_empty() {
        let _ = crate::inspect_load::load(args, &output)?;
    }
    #[cfg(target_os = "linux")]
    result_json::write_action_result(
        &report,
        (0, "Success."),
        (0, args.strict_enabled()),
        &[],
        &[],
    );
    Ok(())
}

async fn run_slice(args: &SliceArgs, warnings: &mut PositionalWarnings) -> Result<(), CliFailure> {
    if assembly::requested(args) {
        let mut diagnostics = diagnostics::DiagnosticLog::standard();
        return assembly::slice(args, &mut diagnostics).await;
    }
    require_single_input(&args.inputs);
    ensure_supported_input(args.input())?;
    let extension = input_extension(args.input());
    if args.selection.is_some() && extension.as_deref() != Some("3mf") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "--slice requires 3MF project input",
        )
        .into());
    }
    if extension.as_deref() != Some("3mf") && args.dump_moves.is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "--dump-moves requires 3MF project input",
        )
        .into());
    }
    if args.overrides.is_some() && extension.as_deref() != Some("3mf") {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "--overrides requires 3MF project input",
        )
        .into());
    }
    if extension.as_deref() == Some("3mf") && args.options.is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "--options is not supported for 3MF project input",
        )
        .into());
    }
    if let Some(datadir) = &args.datadir
        && !datadir.as_os_str().is_empty()
        && !datadir.exists()
        && let Err(error) = fs::create_dir_all(datadir)
    {
        eprintln!(
            "Could not create data directory: {}: {error}\nsetup params error",
            datadir.display()
        );
        std::process::exit(-2);
    }
    let overrides = match &args.overrides {
        None => ares_core::ConfigOverrides::default(),
        Some(json) => ares_core::ConfigOverrides::from_json(json.as_bytes())
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error.to_string()))?,
    };
    failure::validate_cli_config(&overrides);
    let input = match fs::read(args.input()) {
        Ok(input) => input,
        // `CLI_FILE_NOTFOUND` (Utils.hpp:27).
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(CliFailure::missing_input(
                args.input(),
                #[cfg(target_os = "linux")]
                &slice_plates::output_directory(args)
                    .map_or_else(|| args.output().to_owned(), |dir| dir.join("plate_1.gcode")),
            ));
        }
        Err(error) => return Err(error.into()),
    };
    let hub = hub_ams::load(args, &input)?;
    let mut print_status = |status: &ares_core::SlicingStatus<'_>| {
        eprintln!("Percent {}: {}", status.percent, status.text);
    };
    let mut plugin_session = args.plugin.load()?;
    let mut context = args
        .project_actions
        .context(ares_core::SlicerContext::new(0))
        .with_allow_mix_temp(args.allow_mix_temp)
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic);
    if let Some(session) = &mut plugin_session {
        context = context.with_plugin_session(session);
    }
    context = hub_ams::configure(context, hub.as_ref());
    if args.progress {
        context.set_status_callback(&mut print_status);
    }
    if let Some(selection) = args.selection {
        let output_name = std::cell::OnceCell::new();
        let output = slice_plates::output_directory(args)
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("plate_1.gcode");
        let input_file = args
            .input()
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let context =
            crate::gcode_file_sink::with_output(context, (input_file, &output), &output_name);
        return slice_plates::run(
            args.into(),
            selection,
            &input,
            &overrides,
            (context, warnings, &output_name),
        );
    }
    let load_settings = args
        .load_settings
        .as_deref()
        .map(split_native_list)
        .unwrap_or_default();
    let load_filaments = args
        .load_filaments
        .as_deref()
        .map(split_native_list)
        .unwrap_or_default();
    if extension.as_deref() == Some("3mf") {
        let context = context.with_cli_manual_filament_check();
        let map_err = |error| {
            slice_error_to_failure(
                error,
                args.output(),
                #[cfg(target_os = "linux")]
                args.plate.unwrap_or(1),
            )
        };
        let admitted =
            ares_core::CliPresetProject::open(&input, args.allow_newer_file).map_err(map_err)?;
        admitted.check_post_process(&context).map_err(map_err)?;
        crate::positional_warnings::report_mixed_load_warning(admitted.mixed_load_warning());
        failure::reject_technology_mismatch(&admitted, &overrides, args.input(), args.output())?;
        warnings.record(args.input(), args.output(), admitted.substitutions());
        if let Some(catalog) = &args.project_preset_catalog
            && args.load_settings.is_none()
        {
            return project_presets::slice(
                args,
                project_presets::Entry::Catalog(catalog),
                admitted,
                &overrides,
                (context, warnings),
            );
        }
        if !load_settings.is_empty() || !load_filaments.is_empty() {
            return load_settings::slice(
                args,
                admitted,
                &overrides,
                (&load_settings, &load_filaments),
                (context, warnings),
            )
            .await;
        }
        if native_refresh::requested(args)
            && let Some(refresh) = native_refresh::load_admitted(args, &admitted, &load_filaments)?
        {
            return project_presets::slice(
                args,
                project_presets::Entry::Native(&refresh),
                admitted,
                &overrides,
                (context, warnings),
            );
        }
        let resources = installed_resources::resolve(args.resources_dir.as_deref())?;
        return project_presets::slice_embedded(
            args,
            admitted,
            &resources,
            &overrides,
            (context, warnings),
        );
    }
    if args.project_preset_catalog.is_some() && args.load_settings.is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "--project-preset-catalog requires 3MF project input",
        )
        .into());
    }
    if let Some(ext) = extension.as_deref() {
        ensure_cad_bytes_match(
            ext,
            &input,
            args.input(),
            #[cfg(target_os = "linux")]
            args.output(),
        )?;
    }
    if !load_settings.is_empty() || !load_filaments.is_empty() {
        let admitted = ares_core::CliPresetProject::admit(&input, &context).map_err(|error| {
            slice_error_to_failure(
                error,
                args.output(),
                #[cfg(target_os = "linux")]
                args.plate.unwrap_or(1),
            )
        })?;
        return load_settings::slice(
            args,
            admitted,
            &overrides,
            (&load_settings, &load_filaments),
            (context, warnings),
        )
        .await;
    }
    let output = match extension.as_deref() {
        Some(ext @ ("stl" | "step" | "stp")) => {
            if args.orient == Some(1) {
                let label = if ext == "stl" { "STL" } else { "CAD" };
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "automatic orientation of {label} input requires --load-settings or --project-preset-catalog"
                    ),
                )
                .into());
            }
            let options = args.options.as_ref().ok_or_else(|| {
                let label = if ext == "stl" { "STL" } else { "CAD" };
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("{label} input requires --options"),
                )
            })?;
            let options = fs::read(options)?;
            let options = serde_json::from_slice::<ares_core::SliceOptions>(&options)?;
            let filename = args
                .input()
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("input.stl");
            match ares_core::slice_stl_named_validated(input, filename, options).await {
                Ok(gcode) => gcode,
                Err(ares_core::SliceError::ModelRead(_)) => {
                    return Err(CliFailure::invalid_model_input(
                        args.input(),
                        #[cfg(target_os = "linux")]
                        args.output(),
                    ));
                }
                Err(error) => {
                    return Err(slice_error_to_failure(
                        error,
                        args.output(),
                        #[cfg(target_os = "linux")]
                        1,
                    ));
                }
            }
        }
        _ => unreachable!("input extension was validated above"),
    };
    fs::write(args.output(), output)?;
    Ok(())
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
