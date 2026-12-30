use super::{ProjectSettingsRaw, RawConfigValue, SelectedProfile, SliceError};

pub(in crate::project::domain) fn compose(
    profile: SelectedProfile<'_>,
    overrides: &crate::ConfigOverrides,
    bbl_flag: bool,
    seed_bbl_defaults: bool,
) -> Result<
    (
        crate::ProjectSettings,
        ProjectSettingsRaw,
        crate::options::flush_matrix::PreparationContext,
    ),
    SliceError,
> {
    let loaded_filament_count = profile.settings.project.preset.filament_settings_id.0.len();
    let mut preparation =
        crate::options::flush_matrix::PreparationContext::without_saved_project(overrides);
    preparation.bind_filament_count(loaded_filament_count);
    // STL --load-settings is not the BBL 3MF filament-mapping branch
    // (OrcaSlicer.cpp:2275–2277); apply user edits to the composed profile.
    // CLI preset identities are injected after loading settings
    // (OrcaSlicer.cpp:2048,2088,3152–3158,3175–3180), before
    // command-line overrides (:3613–3615). Use the same composed data
    // for both STL paths (profiles/composition.rs:186–211).
    let project = &profile.settings.project;
    let sparse = profile.load_names.is_some()
        && project
            .preset
            .filament_settings_id
            .0
            .iter()
            .any(String::is_empty);
    // Sparse composition already expands vectors to every CLI slot; the
    // ordinary overlay only sees loaded files and would compact the gaps.
    let ordinary = if sparse {
        ProjectSettingsRaw::default()
    } else {
        // The catalog selection has no command-line files; its composed
        // profile already holds the filament's own lists.
        let catalog = ProjectSettingsRaw::default();
        let base = match profile.load_names {
            Some(_) => profile.profile_raw,
            None => &catalog,
        };
        crate::profiles::loaded_filament_ordinary_values(profile.filament_raws, base)?
    };
    let missing_filament = profile.load_names.is_some() && profile.filament_raws.is_empty();
    let mut raw = profile.profile_raw.clone();
    raw.extend_raw(&ordinary);
    if seed_bbl_defaults {
        crate::project::load::initialize_bbl_family_defaults(&mut raw);
    }
    if let Some(names) = profile.load_names {
        let filament_count = project.preset.filament_settings_id.0.len();
        let column_count = match (&names.process_listed, &names.machine_listed) {
            (Some(listed), _) if listed.is_empty() => {
                return Err(SliceError::InvalidInput(
                    "the process file has an empty different_settings_to_system list".to_owned(),
                ));
            }
            (Some(listed), _) => listed.len(),
            (None, Some(listed)) if listed.is_empty() => {
                return Err(SliceError::InvalidInput(
                    "the machine file has an empty different_settings_to_system list".to_owned(),
                ));
            }
            (None, Some(listed)) => listed.len(),
            (None, None) => filament_count + 2,
        };
        let mut columns = vec![String::new(); column_count];
        if let Some(different) = names.process_column(bbl_flag)?
            && let Some(column) = columns.first_mut()
        {
            *column = different.to_owned();
        }
        for (source, different) in names.filament_different.iter().enumerate() {
            let slot = names
                .filament_indices
                .get(source)
                .copied()
                .unwrap_or(source);
            if slot < filament_count
                && let Some(column) = columns.get_mut(slot + 1)
            {
                *column = different.clone();
            }
        }
        if let Some(different) = &names.machine_different
            && let Some(column) = columns.get_mut(filament_count + 1)
        {
            *column = different.clone();
        }
        raw.insert_strings("different_settings_to_system", &columns);
    }
    let mut inherits: Vec<String> = match raw.get("inherits_group") {
        Some(RawConfigValue::List(items)) => items
            .iter()
            .map(|item| match item {
                RawConfigValue::Text(text) => text.clone(),
                other => other.token().unwrap_or_default(),
            })
            .collect(),
        Some(RawConfigValue::Text(text)) => {
            crate::options::unescape_strings_cstyle(text).unwrap_or_default()
        }
        _ => Vec::new(),
    };
    inherits.resize(loaded_filament_count + 2, String::new());
    raw.insert_strings("inherits_group", &inherits);
    let capped = super::cli_machine_limits::apply(&mut raw, profile.load_names, "");
    preparation.sparse_filament_slots = sparse;
    for (key, value) in [
        ("print_settings_id", &project.preset.print_settings_id.0),
        ("printer_settings_id", &project.preset.printer_settings_id.0),
    ] {
        if profile.load_names.is_none() || !value.is_empty() {
            raw.insert(key.to_owned(), RawConfigValue::Text(value.clone()));
        }
    }
    for (key, values) in [
        (
            "filament_settings_id",
            &project.preset.filament_settings_id.0,
        ),
        ("filament_ids", &project.gcode.filament_ids.0),
        (
            "print_compatible_printers",
            &project.preset.print_compatible_printers.0,
        ),
    ] {
        if !missing_filament || key != "filament_settings_id" {
            raw.insert_strings(key, values);
        }
    }
    if let Some(groups) = profile.full_fff_config {
        groups.apply(&mut raw);
    }
    for (key, values) in [
        ("filament_map", &project.gcode.filament_map.0),
        ("filament_self_index", &project.preset.filament_self_index.0),
    ] {
        if missing_filament {
            continue;
        }
        raw.insert(
            key.to_owned(),
            RawConfigValue::List(
                values
                    .iter()
                    .map(|value| RawConfigValue::Text(value.0.to_string()))
                    .collect(),
            ),
        );
    }
    let logical_filaments = project.preset.filament_settings_id.0.len();
    if logical_filaments > 0 {
        raw.ensure_filament_variant_columns(logical_filaments);
    }
    preparation.bind_loaded_nozzle_count(&raw)?;
    let disable_tower = bbl_flag
        && !profile.filament_raws.is_empty()
        && profile.full_fff_config.is_none()
        && raw.contains_key("different_settings_to_system")
        && super::mapped_prime_tower::disable_after_mapping(
            &mut raw,
            profile.settings,
            overrides,
            profile.enable_timelapse,
            (bbl_flag, profile.load_names, false),
        )
        .single_filament;
    let mut settings = if overrides.is_empty() {
        // The composed profile raw is already the post-`handle_legacy`
        // view (`Config.cpp:577-579` normalizes every loaded preset at
        // compose, before any overlay).
        let mut settings = profile.settings.clone();
        if missing_filament {
            let defaults = crate::ProjectRuntimeOptions::default();
            settings.project.gcode.filament_map = defaults.gcode.filament_map;
            settings.project.preset.filament_self_index = defaults.preset.filament_self_index;
        }
        if !sparse {
            let (_, _, ordinary, _) =
                crate::options::json_deserialize::deserialize_config_values(ordinary.into_object())
                    .map_err(SliceError::InvalidInput)?
                    .into_profile_parts();
            ordinary.apply_present(&mut settings.filament);
        }
        if capped {
            settings.printer.machine =
                crate::options::json_deserialize::deserialize_config_values_ref(raw.as_map())
                    .map_err(|error| {
                        SliceError::InvalidInput(format!(
                            "merged project settings are invalid: {error}"
                        ))
                    })?
                    .resolve()
                    .printer
                    .machine;
        }
        // CLI:4250-4259 adds a missing static default once, not once per
        // loaded filament. Typed composition must not invent raw members.
        settings
            .filament
            .restore_absent_defaults(|key| raw.contains_key(key));
        settings
    } else {
        overrides.apply(&mut raw)?;
        // `handle_legacy` on user edits (Config.cpp:577–579) precedes
        // the typed settings rebuild.
        raw.handle_legacy_after_overrides(overrides);
        let mut settings = crate::options::json_deserialize::with_overrides::
            deserialize_config_values_ref_with_overrides(raw.as_map(), overrides)
        .map_err(|error| {
            SliceError::InvalidInput(format!("merged project settings are invalid: {error}"))
        })?
        .resolve();
        if missing_filament {
            let defaults = crate::ProjectRuntimeOptions::default();
            settings.project.preset.filament_settings_id =
                profile.settings.project.preset.filament_settings_id.clone();
            settings.project.gcode.filament_map = defaults.gcode.filament_map;
            settings.project.preset.filament_self_index = defaults.preset.filament_self_index;
        }
        settings
    };
    if disable_tower {
        settings.process.print.enable_prime_tower = crate::OrcaBool(false);
    }
    let nozzle_count = settings.project.print.nozzle_diameter.0.len().max(1);
    let volume_types = crate::options::nozzle_types::normalize_cli_volume_types(
        &mut raw,
        overrides,
        nozzle_count,
        &profile
            .settings
            .printer
            .remaining
            .default_nozzle_volume_type
            .0,
    )?;
    settings.project.gcode.nozzle_volume_type = crate::NozzleVolumeTypes(volume_types);
    let variants = raw
        .get("filament_extruder_variant")
        .map(|value| {
            let value = match value {
                RawConfigValue::Text(token) => {
                    crate::options::json_deserialize::decode(crate::OptionValueKind::Strings, token)
                        .unwrap_or(RawConfigValue::List(Vec::new()))
                }
                value => value.clone(),
            };
            (0..value.len())
                .filter_map(|index| value.element(index)?.token())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    if variants.len() > settings.filament.gcode.filament_extruder_variant.0.len() {
        settings.filament.gcode.filament_extruder_variant.0 = variants;
    }
    if let Some(bed) = super::bed_default::apply(
        &mut raw,
        profile.default_bed_type,
        profile.process_sets_bed_type,
        overrides,
        true,
    ) {
        settings.project.print.curr_bed_type = bed;
    }
    preparation.bind_filament_count(logical_filaments);
    let source_settings = settings.clone();
    crate::options::flush_matrix::prepare(&mut settings, &mut raw, &preparation, overrides)?;
    crate::project::write_flush(&mut raw, &settings, &source_settings);
    if profile.full_fff_config.is_some() {
        crate::profiles::FullFffGroups::store(&mut raw);
    }
    // CLI:4243-4244 normalizes mixed metadata for the loaded logical slots.
    let filament_count = loaded_filament_count;
    crate::project::check_mixed_load_raw(&raw, filament_count)?;
    if missing_filament {
        // OrcaSlicer.cpp:3202–3206 allocates the process and machine columns
        // even with no loaded filament preset.
        for key in ["inherits_group", "different_settings_to_system"] {
            if !raw.contains_key(key) {
                raw.insert_strings(key, &[String::new(), String::new()]);
            }
        }
    } else {
        super::resize_mixed_filament_metadata(&mut raw, filament_count, filament_count);
    }
    Ok((settings, raw, preparation))
}
