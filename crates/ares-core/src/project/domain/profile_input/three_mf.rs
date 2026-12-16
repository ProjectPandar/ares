use super::{
    OverlayContext, Project, SelectedProfile, SliceError, machine_switch, mapped_prime_tower,
    merged_profile_raw, shift_wipe_tower, shrink_to_new_bed_offset,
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
        let preparation = preparation.for_overrides(overrides);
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
        let non_bbl_retained_filaments = load_names.is_some()
            && !project.documents.bbl_family_3mf
            && selected == 0
            && project_embedded_count > 0;
        // OrcaSlicer.cpp:2528-2529: with no presets and no filaments loaded the
        // count stays zero and the CLI run continues.
        let bare_cli_load = selected == 0
            && load_names.is_some_and(|names| names.machine.is_none() && names.process.is_none());
        if filament_count == 0 && !non_bbl_retained_filaments && !bare_cli_load {
            return Err(SliceError::InvalidInput(
                "project embeds no filament selection".to_owned(),
            ));
        }
        if selected > filament_count {
            return Err(SliceError::InvalidInput(format!(
                "selection has {selected} filaments but the project embeds {embedded_count}"
            )));
        }

        let filament_indices =
            load_names.map_or(&[][..], |names| names.filament_indices.as_slice());
        if let Some(&last) = filament_indices.last()
            && last >= filament_count
        {
            return Err(SliceError::InvalidInput(format!(
                "selection targets filament slot {} but the project embeds {embedded_count}",
                last + 1
            )));
        }
        let switch = machine_switch(
            &embedded_raw,
            settings,
            project.documents.bbl_family_3mf,
            cli_bbl_3mf,
        );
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
        // User overrides apply last (`Config.cpp:461`).
        overrides.apply(&mut merged)?;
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
        let mut resolved =
            crate::options::json_deserialize::deserialize_config_values_ref(merged.as_map())
                .map_err(|error| {
                    SliceError::InvalidInput(format!(
                        "merged project settings are invalid: {error}"
                    ))
                })?
                .resolve();
        // OrcaSlicer.cpp:1640 chooses importer membership before placement.
        project.prepare_import_scope(plate);
        // CLI `shrink_to_new_bed` classifies the bed change and translates the
        // instances and wipe tower (`OrcaSlicer.cpp:4414–4443,4602–4690`).
        // The plater changes bed size without moving instances
        // (`PartPlate.cpp:6423–6440,7083–7102,4180–4235`).
        let offset = (full_fff_config.is_none() && cli_bbl_3mf)
            .then(|| {
                shrink_to_new_bed_offset(&embedded_raw, &resolved, project.instances_world_bbox())
            })
            .flatten();
        if let Some(offset) = offset {
            project.translate_all_instances(offset);
            shift_wipe_tower(&mut merged, offset);
            // The shifted wipe tower reaches the typed view too.
            resolved =
                crate::options::json_deserialize::deserialize_config_values_ref(merged.as_map())
                    .map_err(|error| {
                        SliceError::InvalidInput(format!(
                            "merged project settings are invalid: {error}"
                        ))
                    })?
                    .resolve();
        }

        project.settings = resolved;
        project.documents.project_settings_raw = merged;
        // The plater keeps the key; the CLI creates it only for a BBL-family 3MF.
        let upward = full_fff_config.is_some() || project.documents.bbl_family_3mf;
        project.initialize_cli_loaded_project_config(filament_count, upward);
        Ok((project, preparation))
    }
}
