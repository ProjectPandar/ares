use super::{Action, DirectSliceArgs, invalid};
use crate::failure::CliFailure;
use std::path::Path;

pub(super) fn export_settings_stdout(args: &DirectSliceArgs) -> Result<(), CliFailure> {
    if args.export_settings.as_deref() != Some(Path::new("-")) {
        return Ok(());
    }
    let compatible = [
        Action::ExportSettings,
        Action::Uptodate,
        Action::LoadDefaultFila,
        Action::MinSave,
        Action::Mtcpp,
        Action::Mstpp,
        Action::NoCheck,
        Action::NormativeCheck,
        Action::Pipe,
    ];
    if let Some(action) = args
        .actions
        .ordered()
        .find(|action| !compatible.contains(action))
    {
        return Err(invalid(
            args,
            format!(
                "--export-settings - cannot be combined with --{}\n",
                action.flag()
            ),
        ));
    }
    let mut transforms = Vec::new();
    for (present, id, flag) in [
        (args.arrange.requested(), "arrange", "arrange"),
        (args.repetitions.is_some(), "repetitions", "repetitions"),
        (
            args.ensure_on_bed.is_some(),
            "ensure_on_bed",
            "ensure-on-bed",
        ),
        (args.assemble, "assemble", "assemble"),
        (args.convert_unit, "convert_unit", "convert-unit"),
        (args.orient.is_some(), "orient", "orient"),
        (args.repair.is_some(), "repair", "repair"),
    ] {
        if let Some(position) = present.then(|| args.actions.option_position(id)).flatten() {
            transforms.push((position, flag));
        }
    }
    for flag in args.saved_transform.present_flags() {
        if let Some(position) = args.actions.option_position(&flag.replace('-', "_")) {
            transforms.push((position, flag));
        }
    }
    for flag in args.ground.ground_present_flags() {
        if let Some(position) = args.actions.option_position(&flag.replace('-', "_")) {
            transforms.push((position, flag));
        }
    }
    if let Some((_, flag)) = transforms.into_iter().min_by_key(|(position, _)| *position) {
        return Err(invalid(
            args,
            format!("--export-settings - cannot be combined with --{flag}\n"),
        ));
    }
    Ok(())
}

pub(super) fn loading(
    direct: &mut DirectSliceArgs,
    report: &Path,
    warnings: &mut crate::PositionalWarnings,
    admission: &crate::first_3mf::Admission,
    overrides: Option<&ares_core::ConfigOverrides>,
) -> Result<(), CliFailure> {
    let preset_count = crate::direct_stl::filament_ids::preset_count(direct);
    let first_3mf = direct.inputs.first().is_some_and(|input| {
        input
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
    });
    for (index, input) in direct.inputs.iter().enumerate() {
        if !input.exists() {
            return Err(CliFailure::missing_input(
                input,
                #[cfg(target_os = "linux")]
                report,
            ));
        }
        if index == 0
            && first_3mf
            && (!direct.clone_objects.is_empty() || !direct.load_filament_ids.is_empty())
        {
            return Err(invalid(direct, String::new()));
        }
        if let Some(&id) = direct.load_filament_ids.get(index)
            && id > 0
            && id as usize > preset_count
        {
            direct.diagnostics.error(format_args!(
                "invalid filament_id {} at index {}, max {}",
                id,
                index + 1,
                preset_count
            ));
            return Err(invalid(direct, String::new()));
        }
        if let Some(&count) = direct.clone_objects.get(index)
            && count > 512
        {
            direct.diagnostics.error(format_args!(
                "invalid clone count {} at index {}, max 512",
                count,
                index + 1
            ));
            return Err(invalid(direct, String::new()));
        }
    }
    if direct.load_settings.is_some() || direct.load_filaments.is_some() {
        let settings = direct.load_settings.clone().unwrap_or_default();
        let filaments = direct.load_filaments.clone().unwrap_or_default();
        let mut ctx = crate::preset_sources::PresetReadContext::new(
            direct.datadir.as_deref(),
            report,
            Some(&mut direct.diagnostics),
            Some(warnings),
        );
        crate::preset_sources::read_setting_files(&settings, &mut ctx)?;
        let mut technology = admission
            .project()
            .zip(overrides)
            .and_then(|(project, overrides)| project.printer_technology(overrides))
            .or_else(|| ares_core::cli_printer_technology(&direct.print_overrides));
        crate::preset_sources::read_filament_files(&filaments, &mut technology, &mut ctx)?;
    }
    direct.diagnostics.set_preset_files_reported();
    Ok(())
}

pub(super) fn saved_conflict_reports(
    args: &mut DirectSliceArgs,
    admission: &crate::first_3mf::Admission,
    report: &Path,
    warnings: &mut crate::PositionalWarnings,
) -> (Vec<String>, Vec<String>) {
    let Some(project) = admission.project() else {
        return (Vec::new(), Vec::new());
    };
    let Ok(source) = project.upward_source() else {
        return (Vec::new(), Vec::new());
    };
    let refresh = source.filter(|_| args.uptodate).and_then(|source| {
        crate::native_refresh::load_for_project(
            crate::native_refresh::RefreshInputs {
                datadir: args.datadir.as_deref(),
                resources_dir: None,
                settings: args.uptodate_settings.as_deref(),
                filaments: args.uptodate_filaments.as_deref(),
                #[cfg(target_os = "linux")]
                output: report,
            },
            source,
            Some(&mut args.diagnostics),
        )
        .ok()
    });
    let upward =
        crate::compatible_machine::export_upward(source, refresh.as_ref()).unwrap_or_default();
    let identity = project.saved_printer_identity();
    let downward = crate::downward::load(
        &args.project_actions,
        report,
        (identity.as_ref(), None),
        warnings,
    )
    .ok()
    .and_then(|targets| {
        let selection = args.selection.unwrap_or(0);
        project
            .project()
            .map(|p| p.check_downward(selection, &targets))
    })
    .unwrap_or_default();
    (upward, downward)
}
