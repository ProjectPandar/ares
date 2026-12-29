use super::{
    OverlayContext, Project, SelectedProfile, SliceError, check_variant_change, machine_switch,
    mapped_prime_tower, merged_profile_raw,
};

fn refresh_base(
    embedded_raw: &crate::project::raw_settings::ProjectSettingsRaw,
    profile: &super::SelectedProfile<'_>,
) -> crate::project::raw_settings::ProjectSettingsRaw {
    let mut base = embedded_raw.clone();
    let filament_keys: std::collections::BTreeSet<&String> = profile
        .filament_raws
        .iter()
        .flat_map(|raw| raw.entries().map(|(key, _)| key))
        .collect();
    for (key, value) in profile.profile_raw.entries() {
        let dynamic = matches!(
            key.as_str(),
            "different_settings_to_system"
                | "inherits_group"
                | "compatible_machine_expression_group"
                | "compatible_process_expression_group"
        );
        if filament_keys.contains(key) || dynamic {
            continue;
        }
        base.insert(key.clone(), value.clone());
    }
    base
}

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
        (input, filename, loaded): (
            &[u8],
            &str,
            Option<Box<crate::project::LoadedProfileProject>>,
        ),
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
            None => (
                crate::project::load_project_for_profiles(input, filename)?,
                None,
            ),
        };
        Self::with_3mf_profiles(
            project,
            profile,
            overrides,
            (plate, edits),
            (upward_report, original),
        )
    }

    pub(crate) fn with_3mf_profiles(
        (mut project, preparation): (Self, crate::options::flush_matrix::PreparationContext),
        profile: SelectedProfile<'_>,
        overrides: &crate::ConfigOverrides,
        (plate, edits): (Option<u32>, &crate::plater::PlaterEdits),
        (upward_report, original): (Option<&mut Vec<String>>, Option<Vec<String>>),
    ) -> Result<(Self, crate::options::flush_matrix::PreparationContext), SliceError> {
        let SelectedProfile {
            settings,
            profile_raw,
            load_names,
            retained_refresh,
            full_fff_config,
            ..
        } = profile;
        let cli_bbl_3mf = project.documents.cli_bbl_3mf;
        project.documents.config_composer = if full_fff_config.is_some() {
            super::super::ConfigComposer::FullFffConfig
        } else {
            super::super::ConfigComposer::CliRun
        };
        project.apply_plater_edits(edits);
        let mut preparation = preparation.for_overrides(overrides);
        let embedded_raw = project.documents.project_settings_raw.clone();
        // The CLI composite entry checks the embedded
        // post_process before the profile overlay (`OrcaSlicer.cpp:1682-1690`).
        if profile.validate_post_process {
            crate::project_slice::validate_post_process(&project)?;
        }

        let upward_printers = if project.documents.bbl_family_3mf && load_names.is_some() {
            match original {
                Some(values) => values,
                None => crate::UpwardMachineSource::from_raw_settings(&embedded_raw)?
                    .select(crate::UpwardMachineInput::Embedded)?,
            }
        } else {
            Vec::new()
        };
        if let Some(names) = load_names {
            crate::project_slice::compatibility::reject_incompatible_load_settings(
                &embedded_raw,
                names,
                profile_raw,
                project.documents.bbl_family_3mf,
                &upward_printers,
            )?;
        }
        // OrcaSlicer.cpp:3005 captures the original list even when every
        // filament is replaced. Retained preset refresh follows later.
        if project.documents.bbl_family_3mf
            && load_names.is_some()
            && let Some(report) = upward_report
        {
            *report = upward_printers;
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
        // OrcaSlicer.cpp:3512-3561 builds old_start_indice from the embedded
        // filament count; loading more files than that reads past it (ARD-0123).
        // Refuse before the mixed-slot gate can report a different error for the
        // same undefined input.
        if selected > filament_count {
            return Err(SliceError::LoadedFilamentsExceedProject {
                loaded: selected,
                embedded: filament_count,
            });
        }
        // OrcaSlicer.cpp:4228-4242: reject orphan mixed slots after compatibility
        // and upward_machines capture (`:3005`).
        if full_fff_config.is_none() {
            crate::project::check_mixed_load_raw(&embedded_raw, filament_count)?;
        }
        // OrcaSlicer.cpp:2528-2529: with no presets and no filaments loaded the
        // count stays zero and the CLI run continues.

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
        let retained_refresh = retained_refresh.filter(|_| project.documents.bbl_family_3mf);
        let mut merge_base = match retained_refresh {
            // `update_full_config` (`OrcaSlicer.cpp:3243-3256, 3393-3406`)
            // only reads the embedded+selected merge base when a retained
            // system preset refresh actually runs.
            Some(refresh) => {
                let base = refresh_base(&embedded_raw, &profile);
                refresh.retained(&base, settings)?
            }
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
                cli_bbl_3mf,
            },
        )?;
        if let Some(refresh) = retained_refresh {
            merged = refresh.refresh_after_filament_overlay(
                merged,
                &embedded_raw,
                settings,
                (filament_count, filament_indices, profile.filament_raws),
            )?;
            if filament_count == 0 && refresh.is_cli_uptodate() {
                merged.index_variants_without_filaments();
            }
        }
        if auto_process && load_names.is_some() && full_fff_config.is_none() {
            check_variant_change(
                &embedded_raw,
                &merged,
                profile_raw,
                retained_refresh.is_some(),
            )?;
        }
        if let Some(groups) = full_fff_config {
            groups.apply(&mut merged);
        }
        // `GLCanvas3D::reload_scene` writes the fitted tower into project_config
        // after load; the overlay above otherwise restores the stored position.
        if let Some((x, y)) = &edits.wipe_tower {
            let floats = |values: &[f64]| {
                values
                    .iter()
                    .map(|&value| crate::options::format_number(value))
                    .collect::<Vec<_>>()
            };
            merged.insert_strings("wipe_tower_x", &floats(x));
            merged.insert_strings("wipe_tower_y", &floats(y));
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
        // OrcaSlicer.cpp:4304-4311 applies the FullPrintConfig defaults before
        // ensure_filament_variant_columns.
        merged.fill_embedded_variant_columns(filament_count);
        if !merged.load_interrupted() {
            merged.normalize_preset_filament_config(
                crate::project::raw_settings::SelfIndexRule::PresetBundleLoad,
            )?;
        }
        // The typed build mirrors upstream's fully parsed `m_print_config`:
        // CLI bed classification reads `printable_area` and `printable_height`
        // from the parsed config (`OrcaSlicer.cpp:4350–4354,4371–4382`),
        // `PrintConfigDef` defaults included.
        let mut resolved =
            crate::options::json_deserialize::with_overrides::
                deserialize_config_values_ref_with_overrides(merged.as_map(), overrides)
            .map_err(|error| {
                SliceError::InvalidInput(format!("merged project settings are invalid: {error}"))
            })?
            .resolve();
        let nozzle_count = resolved.project.print.nozzle_diameter.0.len().max(1);
        let volume_types = crate::options::nozzle_types::normalize_cli_volume_types(
            &mut merged,
            overrides,
            nozzle_count,
        )?;
        resolved.project.gcode.nozzle_volume_type = crate::NozzleVolumeTypes(volume_types);
        // CLI bed recentering requires the final positional `is_bbl_3mf`
        // (`OrcaSlicer.cpp:1740,4426`), which a later fresh input resets.
        if full_fff_config.is_none() && cli_bbl_3mf && project.cli_saved_bed.is_none() {
            project.cli_saved_bed =
                project.capture_cli_refresh_bed(&project.documents.project_settings_raw);
        }
        // OrcaSlicer.cpp:1640 chooses importer membership before placement.
        project.prepare_import_scope(plate);
        project.settings = resolved;
        merged.carry_load_interruption(&project.documents.project_settings_raw);
        project.documents.project_settings_raw = merged;
        project.apply_legacy_bbl_wrapping_disable();
        project.documents.project_presets = project_presets;
        if project.merged_saved_first || (project.has_plate_records && !cli_bbl_3mf) {
            project = crate::plater::reload_slice_plate_membership(project);
        }
        preparation.bind_filament_count(filament_count);
        if full_fff_config.is_none() && cli_bbl_3mf {
            project.prepare_cli_flush_matrix(&preparation, overrides)?;
            project = project.recenter_cli_once(plate, profile.enable_timelapse)?;
        }
        // OrcaSlicer.cpp:4228-4242: check merged mixed slots after presets and overrides.
        if full_fff_config.is_none() {
            crate::project::check_mixed_load_raw(
                &project.documents.project_settings_raw,
                filament_count,
            )?;
        }
        project.initialize_cli_loaded_project_config(filament_count);
        project.bind_cli_filament_count(filament_count);
        Ok((project, preparation))
    }
}
