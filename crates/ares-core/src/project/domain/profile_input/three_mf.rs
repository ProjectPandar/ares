use super::{
    OverlayContext, Project, SelectedProfile, SliceError, machine_switch, mapped_prime_tower,
    merged_profile_raw,
};

impl Project {
    /// 3MF selected-profile entry (`OrcaSlicer.cpp:1624-1640` loads the
    /// embedded config as the full-config base; `:2750-2812 update_full_config`
    /// overlays every key the loaded presets supply and keeps the rest).
    ///
    /// `settings` is the selected profile's fully composed config; `profile_raw`
    /// is the chain-expanded presence view and `filament_raws` carries one
    /// merged raw per selected filament for the `:3301` per-slot `set_at`
    /// overlay. Upstream indexes `different_settings_to_system` and
    /// `inherits_group` by `filament_count` (`:2817-2818`). A zero embedded
    /// count takes the loaded count (`:2528-2529`); a nonzero embedded count
    /// still bounds the number of `--load-settings` filaments. A plater
    /// selection's count is its own.
    pub(crate) fn from_3mf_with_profiles(
        (input, loaded): (&[u8], Option<Box<crate::project::LoadedProfileProject>>),
        profile: SelectedProfile<'_>,
        overrides: &crate::ConfigOverrides,
        (plate, edits): (Option<u32>, &crate::plater::PlaterEdits),
        upward_report: Option<&mut Vec<String>>,
    ) -> Result<(Self, crate::options::flush_matrix::PreparationContext), SliceError> {
        let (project, original) = match loaded {
            Some(mut loaded) => {
                let original = loaded.replacement_upward.take();
                (loaded.into_profile_project()?, original)
            }
            None => (crate::project::load_project_for_profiles(input)?, None),
        };
        let cli_bbl_3mf = project.0.documents.bbl_family_3mf;
        Self::with_3mf_profiles(
            project,
            profile,
            overrides,
            (plate, edits),
            (upward_report, original, cli_bbl_3mf),
        )
    }

    pub(crate) fn with_3mf_profiles(
        (mut project, preparation): (Self, crate::options::flush_matrix::PreparationContext),
        profile: SelectedProfile<'_>,
        overrides: &crate::ConfigOverrides,
        (plate, edits): (Option<u32>, &crate::plater::PlaterEdits),
        (upward_report, original, cli_bbl_3mf): (
            Option<&mut Vec<String>>,
            Option<Vec<String>>,
            bool,
        ),
    ) -> Result<(Self, crate::options::flush_matrix::PreparationContext), SliceError> {
        let SelectedProfile {
            settings,
            profile_raw,
            load_names,
            retained_refresh,
            full_fff_config,
            ..
        } = profile;
        project.apply_plater_edits(edits);
        let mut preparation = preparation.for_overrides(overrides);
        let embedded_raw = project.documents.project_settings_raw.clone();
        // The CLI composite entry checks the embedded
        // post_process before the profile overlay (`OrcaSlicer.cpp:1682-1690`).
        if profile.validate_post_process {
            crate::project_slice::validate_post_process(&project)?;
        }

        if let Some(names) = load_names {
            crate::project_slice::compatibility::reject_incompatible_load_settings(
                &embedded_raw,
                names,
                profile_raw,
                project.documents.bbl_family_3mf,
            )?;
        }
        // OrcaSlicer.cpp:3005 captures the original list even when every
        // filament is replaced. Retained preset refresh follows later.
        if project.documents.bbl_family_3mf
            && load_names.is_some()
            && let Some(report) = upward_report
        {
            *report = match original {
                Some(values) => values,
                None => crate::UpwardMachineSource::from_raw_settings(&embedded_raw)?
                    .select(crate::UpwardMachineInput::Embedded)?,
            };
        }

        let selected = settings.project.preset.filament_settings_id.0.len();
        // OrcaSlicer.cpp:1736,1823: the archive config carries no definition
        // defaults, so an absent `filament_settings_id` counts zero filaments.
        let project_embedded_count = project
            .documents
            .project_settings_raw
            .decoded_vector_len("filament_settings_id");
        // OrcaSlicer.cpp:1759,1893,2528-2529: only BBL-family 3MFs initialize
        // filament_count from the archive; unmarked archives start at 0 and take
        // load_filament_count when filaments are supplied. The plater's selection
        // (no `--load-settings` names) saves full_fff_config, one filament per
        // selected preset (PresetBundle.cpp:5651-5660, Plater.cpp:19779).
        let embedded_count = if load_names.is_some() && !project.documents.bbl_family_3mf {
            0
        } else {
            project_embedded_count
        };
        let filament_count = if embedded_count == 0 || load_names.is_none() {
            selected
        } else {
            embedded_count
        };
        // OrcaSlicer.cpp:2528-2529: with no presets and no filaments loaded the
        // count stays zero and the CLI run continues. Loading more filaments
        // than an embedded project saves reads past Native's per-variant tables
        // (ARD-0123), so the CLI refuses with the typed error.
        if selected > filament_count {
            return Err(SliceError::LoadedFilamentsExceedProject {
                loaded: selected,
                embedded: filament_count,
            });
        }

        let filament_indices =
            load_names.map_or(&[][..], |names| names.filament_indices.as_slice());
        if let Some(&last) = filament_indices.last()
            && last >= filament_count
        {
            return Err(SliceError::LoadedFilamentsExceedProject {
                loaded: last + 1,
                embedded: filament_count,
            });
        }
        let switch = machine_switch(
            &embedded_raw,
            settings,
            profile_raw,
            load_names,
            (project.documents.bbl_family_3mf, cli_bbl_3mf),
        )?;
        let auto_process = switch.is_some();
        let switch_system_name = switch.as_ref().map(|switch| switch.system_name.clone());
        let current_process_name = embedded_raw
            .get("print_settings_id")
            .and_then(super::RawConfigValue::token)
            .unwrap_or_default();
        let mut merge_base = match retained_refresh {
            Some(refresh) => refresh.retained(&embedded_raw, settings)?,
            None => embedded_raw.clone(),
        };
        // OrcaSlicer.cpp:1759,3168: load_project_preset only runs for non-empty
        // BBL-loaded system names.
        if project.documents.bbl_family_3mf {
            crate::profiles::apply_retained_preset_defaults(
                &mut merge_base,
                Some((settings, retained_refresh)),
            )?;
        }
        let mut merged = merged_profile_raw(
            &embedded_raw,
            merge_base,
            &profile,
            OverlayContext {
                slots: super::overlay::FilamentSlots {
                    selected,
                    filament_indices,
                },
                embedded_count: filament_count,
                machine_switch: switch,
            },
        )?;
        if let Some(refresh) = retained_refresh {
            merged = refresh.refresh_after_filament_overlay(
                merged,
                &embedded_raw,
                settings,
                (filament_count, filament_indices, profile.filament_raws),
            )?;
        }
        if auto_process
            && load_names
                .and_then(|names| names.process.as_ref())
                .is_none()
        {
            let root = load_names.and_then(|names| names.resources_root.as_deref());
            machine_switch_default_process(&embedded_raw, &merged, root)?;
        }
        if let Some(groups) = full_fff_config {
            groups.apply(&mut merged);
        }
        // `CLI::run:1820` only records the imported printer name for BBL-family 3MF.
        let original_printer = if project.documents.bbl_family_3mf
            && let Some(super::RawConfigValue::Text(name)) = embedded_raw.get("printer_settings_id")
        {
            name.as_str()
        } else {
            ""
        };
        super::cli_machine_limits::apply(&mut merged, load_names, original_printer);
        preparation.bind_loaded_nozzle_count(&merged)?;
        // User overrides apply last (`Config.cpp:461`).
        overrides.apply(&mut merged)?;
        // OrcaSlicer.cpp:3009-3054 creates the retained process preset for a
        // BBL machine switch before the later prime-tower mapping mutates the
        // live config.
        let mut project_presets = project.documents().project_presets.clone();
        if auto_process {
            let name = merged
                .get("print_settings_id")
                .and_then(super::RawConfigValue::token)
                .unwrap_or_default();
            if let Some(existing) = project_presets.iter().find(|preset| {
                preset.kind == crate::project::ProjectPresetKind::Print
                    && preset.name == current_process_name
            }) {
                let new_name = format!("{}(auto)", existing.name);
                let bytes = crate::project::export::append_auto_process_preset(
                    &existing.bytes,
                    &new_name,
                    switch_system_name.as_deref().unwrap_or_default(),
                )?;
                project_presets.push(crate::project::ProjectPreset {
                    kind: crate::project::ProjectPresetKind::Print,
                    name: new_name,
                    bytes,
                });
            } else {
                let compatible = merged
                    .get("print_compatible_printers")
                    .cloned()
                    .unwrap_or_else(|| super::RawConfigValue::List(Vec::new()));
                let inherits = merged
                    .get("inherits")
                    .and_then(super::RawConfigValue::token)
                    .unwrap_or_default();
                let bytes = crate::project::export::write_process_preset(
                    &merged,
                    &name,
                    &compatible,
                    &inherits,
                )?;
                project_presets.push(crate::project::ProjectPreset {
                    kind: crate::project::ProjectPresetKind::Print,
                    name,
                    bytes,
                });
            }
        }
        // The one-colour prime-tower rule is CLI::run's alone (OrcaSlicer.cpp:2531-2535,
        // 4316-4343); the plater applies full_fff_config as it is (Plater.cpp:11429-11442).
        // It needs a BBL-family 3MF (`is_bbl_3mf`, :2531).
        if full_fff_config.is_some() {
            crate::profiles::FullFffGroups::store(&mut merged);
        } else if cli_bbl_3mf && (load_names.is_none() || selected > 0) {
            // CLI::run:2531 requires at least one loaded filament, not one embedded filament.
            mapped_prime_tower::disable_after_mapping(
                &mut merged,
                settings,
                overrides,
                profile.enable_timelapse,
            );
        }
        // Apply `set_deserialize`/`handle_legacy` (`Config.cpp:577-579`) to
        // merged option tokens before the typed builder and `is_value_valid`
        // loop see them. Already-bound bookkeeping is not an input token.
        merged.handle_legacy_after_merge(overrides);
        // Absent variant vectors take the full-config defaults here
        // (`OrcaSlicer.cpp:4250-4259`); a composed preset's bundle nils
        // stay absent and inherit at slice time.
        merged.complete_filament_variant_defaults(false)?;
        merged.normalize_preset_filament_config(
            crate::project::raw_settings::SelfIndexRule::PresetBundleLoad,
        )?;
        // The typed build mirrors upstream's fully parsed `m_print_config`:
        // CLI bed classification reads `printable_area` and `printable_height`
        // from the parsed config (`OrcaSlicer.cpp:4350–4354,4371–4382`),
        // `PrintConfigDef` defaults included.
        let resolved =
            crate::options::json_deserialize::with_overrides::
                deserialize_config_values_ref_with_overrides(merged.as_map(), overrides)
            .map_err(|error| {
                SliceError::InvalidInput(format!("merged project settings are invalid: {error}"))
            })?
            .resolve();
        // CLI bed recentering requires the final positional `is_bbl_3mf`
        // (`OrcaSlicer.cpp:1740,4426`), which a later fresh input resets.
        let saved_bed = if full_fff_config.is_none() && cli_bbl_3mf {
            project.capture_cli_refresh_bed()
        } else {
            None
        };
        // OrcaSlicer.cpp:1640 chooses importer membership before placement.
        project.prepare_import_scope(plate);
        project.settings = resolved;
        project.documents.project_settings_raw = merged;
        project.apply_legacy_bbl_wrapping_disable();
        project.documents.project_presets = project_presets;
        if project.merged_saved_first {
            project = crate::plater::reload_slice_plate_membership(project);
        }
        if let Some(bed) = saved_bed {
            project = bed.recenter(project, plate, profile.enable_timelapse)?;
        }
        // The plater keeps the key; the CLI creates it only for a BBL-family 3MF.
        let upward = full_fff_config.is_some() || project.documents.bbl_family_3mf;
        project.initialize_cli_loaded_project_config(filament_count, upward);
        project.bind_cli_filament_count(filament_count);
        preparation.bind_filament_count(filament_count);
        Ok((project, preparation))
    }
}

/// `OrcaSlicer.cpp:3445-3482`: a BBL machine switch with no loaded process
/// and a changed extruder/printer-variant layout loads the new machine's
/// default process from `profiles/BBL/process_full/<default_print_profile>.json`.
/// The installed resources carry no process_full directory, so the lookup
/// reaches `load_config_file`'s missing-file `CLI_FILE_NOTFOUND` (`-3`), or
/// `CLI_CONFIG_FILE_ERROR` (`-5`) when the machine names no default process.
fn machine_switch_default_process(
    embedded: &crate::project::raw_settings::ProjectSettingsRaw,
    merged: &crate::project::raw_settings::ProjectSettingsRaw,
    resources_root: Option<&str>,
) -> Result<(), SliceError> {
    let count = |raw: &crate::project::raw_settings::ProjectSettingsRaw, key: &str| {
        raw.get(key)
            .map_or(1, crate::project::raw_settings::RawConfigValue::len)
    };
    let nozzles_changed = count(embedded, "nozzle_diameter") != count(merged, "nozzle_diameter");
    let variants_changed =
        count(embedded, "print_extruder_variant") != count(merged, "printer_extruder_variant");
    if !nozzles_changed && !variants_changed {
        return Ok(());
    }
    let default_process = merged
        .get("default_print_profile")
        .and_then(|value| value.element(0))
        .and_then(crate::project::raw_settings::RawConfigValue::token)
        .unwrap_or_default();
    if default_process.is_empty() {
        return Err(SliceError::InvalidPresetFile(
            crate::PresetFileFailure::Message(
                "machine_switch: default process configis null, should not happen".to_owned(),
            ),
        ));
    }
    let relative = format!("profiles/BBL/process_full/{default_process}.json");
    let path = resources_root.map_or(relative.clone(), |root| {
        std::path::Path::new(root)
            .join(&relative)
            .display()
            .to_string()
    });
    let upward = embedded
        .get("upward_compatible_machine")
        .or_else(|| merged.get("upward_compatible_machine"))
        .map_or_else(Vec::new, |value| {
            (0..value.len())
                .filter_map(|index| value.element(index))
                .filter_map(crate::project::raw_settings::RawConfigValue::token)
                .collect()
        });
    Err(SliceError::PresetFileNotFound { path, upward })
}
