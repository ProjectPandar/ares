use std::{fs, io, sync::Arc};

use crate::{
    args::{SliceArgs, require_single_input},
    assembly, diagnostics, failure,
    failure::{CliFailure, slice_error_to_failure},
    first_3mf, hub_ams, installed_resources, load_settings, native_refresh,
    positional_warnings::PositionalWarnings,
    project_checks::{
        ensure_cad_bytes_match, ensure_supported_input, input_extension, split_native_list,
    },
    project_presets, slice_plates,
};

pub(super) async fn run(
    args: &SliceArgs,
    warnings: &mut PositionalWarnings,
    admission: &mut first_3mf::Admission,
) -> Result<(), CliFailure> {
    if assembly::requested(args) {
        let mut diagnostics = diagnostics::DiagnosticLog::standard();
        return assembly::slice(args, &mut diagnostics).await;
    }
    #[cfg(target_os = "linux")]
    let missing_output = slice_plates::output_directory(args)
        .map_or_else(|| args.output().to_owned(), |dir| dir.join("plate_1.gcode"));
    if let Some(input) = args.inputs.first()
        && !input.exists()
    {
        return Err(CliFailure::missing_input(
            input,
            #[cfg(target_os = "linux")]
            &missing_output,
        ));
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
    if args.selection.is_none() && args.project_actions.load_custom_gcodes.is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "--load-custom-gcodes requires --slice",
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
    let mut overrides = match &args.overrides {
        None => ares_core::ConfigOverrides::default(),
        Some(json) => ares_core::ConfigOverrides::from_json(json.as_bytes())
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error.to_string()))?,
    };
    overrides.set_preset_bundle_error(
        args.print_overrides
            .preset_bundle_error()
            .map(str::to_owned),
    );
    failure::validate_cli_config(&overrides);
    let mut diagnostics = diagnostics::DiagnosticLog::standard();
    let (preloaded_bytes, preloaded_project) = if extension.as_deref() == Some("3mf") {
        admission.take_with_bytes()
    } else {
        (None, None)
    };
    let input_arc = match preloaded_bytes {
        Some(input) => input,
        None => match fs::read(args.input()) {
            Ok(input) => Arc::new(input),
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
        },
    };
    let input = input_arc.as_slice();
    let hub = hub_ams::load(args, input)?;
    let mut print_status = |status: &ares_core::SlicingStatus<'_>| {
        eprintln!("Percent {}: {}", status.percent, status.text);
    };
    let mut plugin_session = args.plugin.load()?;
    let arrange_mode = match args.arrange {
        Some(0) => ares_core::CliArrangeMode::Disable,
        Some(1) => ares_core::CliArrangeMode::Force,
        _ => ares_core::CliArrangeMode::Auto,
    };
    let mut context = args
        .project_actions
        .context(ares_core::SlicerContext::new(0))
        .with_allow_mix_temp(args.allow_mix_temp)
        .with_cli_arrange_mode(arrange_mode)
        .with_cli_arrange_rotations(args.allow_rotations)
        .with_cli_align_to_y_axis(args.align_to_y_axis)
        .with_cli_allow_multicolor_oneplate(args.allow_multicolor_oneplate)
        .with_cli_load_placement(true)
        .with_tree_support_diagnostic(&crate::diagnostics::tree_support_diagnostic)
        .with_orientation_diagnostic(&crate::orientation::print);
    if let Some(session) = &mut plugin_session {
        context = context.with_plugin_session(session);
    }
    context = hub_ams::configure(context, hub.as_ref());
    if args.progress {
        context.set_status_callback(&mut print_status);
    }
    if let Some(selection) = args.selection {
        let output_name = std::cell::RefCell::new(None);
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
        let mut options: slice_plates::PlateOptions = args.into();
        options.diagnostics = Some(&mut diagnostics);
        let pipe = crate::progress_pipe::ProgressPipe::default();
        return slice_plates::run(
            options,
            (selection, input_arc.clone(), preloaded_project),
            &overrides,
            (context, warnings, &output_name),
            &pipe,
        )
        .map(|_| ());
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
        let mut admitted = match preloaded_project {
            Some(project) => project,
            None => ares_core::CliPresetProject::open_3mf(
                input_arc.clone(),
                args.allow_newer_file,
                &args.input().to_string_lossy(),
            )
            .map_err(map_err)?,
        };
        if let Err(error) = admitted.check_post_process(&context) {
            if matches!(error, ares_core::SliceError::PostProcessNotSupported) {
                diagnostics.post_process_rejected(admitted.post_process_count());
            }
            return Err(map_err(error));
        }
        failure::reject_technology_mismatch(&admitted, &overrides, args.input(), args.output())?;
        admitted
            .apply_uptodate_unmarked((
                args.uptodate,
                !load_settings.is_empty(),
                !load_filaments.is_empty(),
            ))
            .map_err(map_err)?;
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
                (context, warnings, &mut diagnostics),
            )
            .await;
        }
        if native_refresh::requested(args)
            && let Some(refresh) =
                native_refresh::load_admitted(args, &admitted, &load_filaments, &mut diagnostics)?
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
            input,
            args.input(),
            #[cfg(target_os = "linux")]
            args.output(),
        )?;
    }
    if !load_settings.is_empty() || !load_filaments.is_empty() {
        let admitted = ares_core::CliPresetProject::admit(
            input_arc.clone(),
            &context,
            &args.input().to_string_lossy(),
        )
        .map_err(|error| {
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
            (context, warnings, &mut diagnostics),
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
