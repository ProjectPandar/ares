use std::{
    fs, io,
    path::{Component, Path},
};

use ares_core::{
    CliPresetProject, LoadSettingsFile, LoadSettingsRequest, LoadedPresetSources,
    NativeRefreshFile, NativeRefreshPresets, PresetCatalogHandle, ProfileKind, UpwardMachineSource,
};

mod explicit;
mod retained;

use crate::{SliceArgs, diagnostics::DiagnosticLog, failure::CliFailure, split_native_list};

pub(super) struct RefreshInputs<'a> {
    pub datadir: Option<&'a Path>,
    pub resources_dir: Option<&'a Path>,
    pub settings: Option<&'a str>,
    pub filaments: Option<&'a str>,
    #[cfg(target_os = "linux")]
    pub output: &'a Path,
}

pub(super) fn requested(args: &SliceArgs) -> bool {
    args.uptodate
        && args.project_preset_catalog.is_none()
        && args
            .input()
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
}

pub(super) fn load_admitted(
    args: &SliceArgs,
    input: &ares_core::CliPresetProject,
    load_filaments: &[&str],
    log: &mut DiagnosticLog,
) -> Result<Option<NativeRefreshPresets>, CliFailure> {
    if !requested(args) {
        return Ok(None);
    }
    let Some(source) = input
        .upward_source()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?
    else {
        return Ok(None);
    };
    let inputs = RefreshInputs {
        datadir: args.datadir.as_deref(),
        resources_dir: args.resources_dir.as_deref(),
        settings: args.uptodate_settings.as_deref(),
        filaments: args
            .uptodate_filaments
            .as_deref()
            .filter(|_| load_filaments.is_empty()),
        #[cfg(target_os = "linux")]
        output: args.output(),
    };
    let replaced = load_filaments
        .iter()
        .map(|label| !label.is_empty())
        .collect::<Vec<_>>();
    load(&inputs, source, &replaced, Some(log)).map(Some)
}

pub(super) fn load_for_project(
    inputs: RefreshInputs<'_>,
    source: &UpwardMachineSource,
    log: Option<&mut DiagnosticLog>,
) -> Result<NativeRefreshPresets, CliFailure> {
    load(&inputs, source, &[], log)
}

pub(super) fn load_for_replacement(
    mut inputs: RefreshInputs<'_>,
    admitted: &mut CliPresetProject,
    (settings, filaments, sources): (
        &[LoadSettingsFile<'_>],
        &[LoadSettingsFile<'_>],
        &LoadedPresetSources,
    ),
    log: Option<&mut DiagnosticLog>,
) -> Result<(Option<NativeRefreshPresets>, bool), CliFailure> {
    if !filaments.is_empty() {
        inputs.filaments = None;
    }
    let mut refresh = if inputs.settings.is_some()
        && let Some(source) = admitted
            .upward_source()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?
    {
        inputs.filaments = None;
        Some(load(&inputs, source, &replacement_mask(filaments), log)?)
    } else {
        None
    };
    crate::compatible_machine::prepare_replacement_upward(
        admitted,
        inputs.resources_dir,
        refresh.as_ref(),
    )?;
    let uptodate = refresh.is_some();
    // CLI::run:2793–2817 still resolves the saved filament when only a process is supplied.
    if inputs.settings.is_none()
        && admitted.is_bbl_family_3mf()
        && filaments.is_empty()
        && let [file] = settings
        && file
            .config_type(sources)
            .is_ok_and(|kind| kind == "process")
    {
        let resources = crate::installed_resources::resolve(inputs.resources_dir)?;
        refresh = Some(NativeRefreshPresets {
            system_catalog: Some(crate::project_presets::load_system_catalog(
                &resources,
                inputs.datadir,
                admitted.upward_source().map_err(io::Error::other)?,
            )?),
            ..Default::default()
        });
    }
    Ok((refresh, uptodate))
}

pub(super) fn load_for_saved_export(
    args: &crate::settings_export::SavedExport<'_>,
    source: Option<&UpwardMachineSource>,
    presets: &LoadSettingsRequest<'_>,
    log: Option<&mut DiagnosticLog>,
) -> Result<(Option<NativeRefreshPresets>, Option<PresetCatalogHandle>), CliFailure> {
    if !args.uptodate && !args.actions.skip_modified_gcodes {
        if !presets.filaments.is_empty() {
            // OrcaSlicer.cpp:2789-2814 refreshes the unloaded BBL filament
            // slots even without --uptodate when explicit filaments replace
            // some slots; the resolver miss keeps the project slot.
            let Some(source) = source else {
                return Ok((None, None));
            };
            let resources = crate::installed_resources::resolve(None)?;
            let catalog = crate::project_presets::load_system_catalog(
                &resources,
                args.datadir,
                Some(source),
            )?;
            return Ok((
                Some(NativeRefreshPresets {
                    system_catalog: Some(catalog),
                    replaced_filaments: replacement_mask(presets.filaments),
                    ..Default::default()
                }),
                None,
            ));
        }
        // The plain saved route complement-fills machine/process from the
        // installed catalog for every family (`OrcaSlicer.cpp:3197-3200`);
        // the filament catalog application keeps its own gate in core.
        let catalog = if presets.settings.is_empty() && presets.filaments.is_empty() {
            let resources = crate::installed_resources::resolve(None)?;
            Some(crate::project_presets::load_system_catalog(
                &resources,
                args.datadir,
                source,
            )?)
        } else {
            None
        };
        return Ok((None, catalog));
    }
    let Some(source) = source else {
        return Ok((None, None));
    };
    let filaments = presets.filaments;
    let inputs = RefreshInputs {
        datadir: args.datadir,
        resources_dir: None,
        settings: args.uptodate_settings.filter(|_| args.uptodate),
        filaments: args
            .uptodate_filaments
            .filter(|_| args.uptodate && filaments.is_empty()),
        #[cfg(target_os = "linux")]
        output: args.report,
    };
    let refresh = load(&inputs, source, &replacement_mask(filaments), log)?;
    Ok((Some(refresh), None))
}

fn replacement_mask(filaments: &[LoadSettingsFile<'_>]) -> Vec<bool> {
    filaments
        .iter()
        .map(|file| !file.label.is_empty())
        .collect()
}

fn load(
    inputs: &RefreshInputs<'_>,
    source: &UpwardMachineSource,
    replaced_filaments: &[bool],
    mut log: Option<&mut DiagnosticLog>,
) -> Result<NativeRefreshPresets, CliFailure> {
    let resources = crate::installed_resources::resolve(inputs.resources_dir)?;
    let bbl = resources.join("profiles/BBL");
    let mut presets = NativeRefreshPresets::default();
    let mut resolver = explicit::RefreshSources::default();
    let settings = list(inputs.settings);
    if settings.is_empty() {
        presets.machine = resource(inputs, &bbl, "machine_full", source.system_printer())?;
        presets.process = resource(inputs, &bbl, "process_full", source.system_process())?;
    } else {
        for path in settings {
            let file = resolver.load_explicit_refresh(inputs, path)?;
            let supplied = file.kind();
            let (kind, name, target) = match supplied {
                ProfileKind::Machine => ("machine", source.system_printer(), &mut presets.machine),
                ProfileKind::Process => ("process", source.system_process(), &mut presets.process),
                ProfileKind::Filament => {
                    explicit::log_invalid_settings_type(log.as_deref_mut(), path);
                    return Err(explicit::config_error_empty(inputs));
                }
            };
            if file.name() != name {
                explicit::log_wrong_name(log.as_deref_mut(), kind, file.name(), name);
                return Err(explicit::config_error_empty(inputs));
            }
            *target = Some(file);
            if supplied == ProfileKind::Machine {
                presets.supplied_machine = true;
            }
        }
    }

    let names = source.system_filaments();
    presets.replaced_filaments = (0..names.len())
        .map(|slot| replaced_filaments.get(slot).copied().unwrap_or(false))
        .collect();
    let (filaments, filament_ids) = retained::load_retained_filaments(
        inputs,
        &bbl,
        names,
        &presets.replaced_filaments,
        (&mut resolver, log),
    )?;
    presets.filaments = filaments;
    presets.filament_ids = filament_ids;
    let missing_unreplaced_filament = presets
        .filaments
        .iter()
        .zip(&presets.replaced_filaments)
        .any(|(file, replaced)| file.is_none() && !replaced);
    if (presets.machine.is_none() || presets.process.is_none() || missing_unreplaced_filament)
        && resources.join("profiles").is_dir()
    {
        presets.system_catalog = Some(crate::project_presets::load_system_catalog(
            &resources,
            inputs.datadir,
            Some(source),
        )?);
    }
    Ok(presets)
}

fn list(value: Option<&str>) -> Vec<&str> {
    value
        .filter(|value| !value.is_empty())
        .map(split_native_list)
        .unwrap_or_default()
}

fn resource(
    inputs: &RefreshInputs<'_>,
    bbl: &Path,
    kind: &str,
    name: &str,
) -> Result<Option<NativeRefreshFile>, CliFailure> {
    let mut components = Path::new(name).components();
    if !matches!(
        (components.next(), components.next()),
        (Some(Component::Normal(_)), None)
    ) {
        return Ok(None);
    }
    let path = bbl.join(kind).join(format!("{name}.json"));
    match fs::read(&path) {
        Ok(bytes) => {
            let file = parse(inputs, &bytes, &path)?;
            if kind == "filament_full" && file.kind() != ProfileKind::Filament {
                return Err(config_error(
                    inputs,
                    format!(
                        "unknown config type {} of file {} in load-filaments",
                        type_name(file.kind()),
                        path.display()
                    ),
                ));
            }
            Ok(Some(file))
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(config_error(
            inputs,
            format!(
                "Loading setting file \"{}\" failed: {error}",
                path.display()
            ),
        )),
    }
}

fn type_name(kind: ProfileKind) -> &'static str {
    match kind {
        ProfileKind::Machine => "machine",
        ProfileKind::Process => "process",
        ProfileKind::Filament => "filament",
    }
}

fn parse(
    inputs: &RefreshInputs<'_>,
    bytes: &[u8],
    path: &Path,
) -> Result<NativeRefreshFile, CliFailure> {
    NativeRefreshFile::from_json(bytes).map_err(|error| {
        config_error(
            inputs,
            format!(
                "Loading setting file \"{}\" failed: {error}",
                path.display()
            ),
        )
    })
}

fn config_error(inputs: &RefreshInputs<'_>, message: String) -> CliFailure {
    #[cfg(not(target_os = "linux"))]
    let _ = inputs;
    CliFailure::config_file_error(
        #[cfg(target_os = "linux")]
        inputs.output,
        format!("{message}\n"),
    )
}
