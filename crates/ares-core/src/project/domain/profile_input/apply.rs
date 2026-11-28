//! Existing selected-profile overlay over an already loaded Model.

use super::{
    OverlayContext, Project, SelectedProfile, SliceError, machine_switch, mapped_prime_tower,
    merged_profile_raw, shift_wipe_tower, shrink_to_new_bed_offset,
};
use crate::options::ProjectSettingsBuilder;

impl Project {
    pub(crate) fn apply_profiles_for_slice(
        self,
        profile: SelectedProfile<'_>,
        overrides: &crate::ConfigOverrides,
        plate: Option<u32>,
        preparation: crate::options::flush_matrix::PreparationContext,
    ) -> Result<(Self, crate::options::flush_matrix::PreparationContext), SliceError> {
        let mut project = self;
        let SelectedProfile {
            settings,
            profile_raw,
            filament_raws,
            validate_post_process,
            enable_timelapse,
            load_names,
            retained_refresh,
            full_fff_config,
        } = profile;
        let preparation = preparation.for_overrides(overrides);
        let embedded_raw = project.documents.project_settings_raw.clone();
        // O5: the CLI composite entry checks the **embedded**
        // post_process before the profile overlay (`OrcaSlicer.cpp:1682-1690`).
        if validate_post_process {
            crate::project_slice::validate_post_process(&project)?;
        }

        let selected = settings.project.preset.filament_settings_id.0.len();
        let embedded_count = project
            .settings()
            .project
            .preset
            .filament_settings_id
            .0
            .len();
        // OrcaSlicer.cpp:2528-2529 uses the loaded count only for zero.
        let filament_count = if embedded_count == 0 {
            selected
        } else {
            embedded_count
        };
        if filament_count == 0 {
            return Err(SliceError::InvalidInput(
                "project embeds no filament selection".to_owned(),
            ));
        }
        if selected > filament_count {
            return Err(SliceError::InvalidInput(format!(
                "selection has {selected} filaments but the project embeds {embedded_count}"
            )));
        }

        let switch = machine_switch(&embedded_raw, settings, project.documents.bbl_family_3mf);
        let mut merge_base = embedded_raw.clone();
        crate::profiles::apply_retained_preset_defaults(&mut merge_base, Some(settings))?;
        let mut merged = merged_profile_raw(
            &embedded_raw,
            merge_base,
            &SelectedProfile {
                settings,
                profile_raw,
                filament_raws,
                validate_post_process,
                enable_timelapse,
                load_names,
                retained_refresh,
                full_fff_config,
            },
            OverlayContext {
                slots: super::overlay::FilamentSlots {
                    selected,
                    filament_indices: &[],
                },
                embedded_count: filament_count,
                machine_switch: switch,
            },
        )?;
        // M854 edit order: user overrides apply last (`Config.cpp:461`).
        overrides.apply(&mut merged)?;
        mapped_prime_tower::disable_after_mapping(
            &mut merged,
            settings,
            overrides,
            enable_timelapse,
        );
        // `set_deserialize`/`handle_legacy` runs on every option token the
        // merged config carries — embedded base and profile overlay alike
        // (`Config.cpp:577-579`) — so the raw view is post-legacy before the
        // typed builder and the `is_value_valid` loop see it.
        merged.handle_legacy();
        // The typed build mirrors upstream's fully parsed `m_print_config`:
        // the bed classification reads it exactly like `opt_float(
        // "printable_height")`/`opt<ConfigOptionPoints>(
        // "printable_area")` over the fully parsed config
        // (`OrcaSlicer.cpp:3711,3708`), `PrintConfigDef` defaults included.
        let mut resolved = crate::options::json_deserialize::deserialize_preset_config::<
            ProjectSettingsBuilder,
        >(merged.clone().into_object())
        .map_err(|error| {
            SliceError::InvalidInput(format!("merged project settings are invalid: {error}"))
        })?
        .resolve();
        // OrcaSlicer.cpp:1640 chooses importer membership before placement.
        project.prepare_import_scope(plate);
        // `shrink_to_new_bed` (`OrcaSlicer.cpp:3766-3796`): a BBL-family 3mf
        // re-centers onto the loaded machine's bed — the embedded bed being
        // smaller sets `shrink = 1`, and every instance plus the wipe tower
        // shifts by the bed-center delta (`:3958-4053 translate_models`).
        let offset = project
            .documents
            .bbl_family_3mf
            .then(|| {
                shrink_to_new_bed_offset(&embedded_raw, &resolved, project.instances_world_bbox())
            })
            .flatten();
        if let Some(offset) = offset {
            project.translate_all_instances(offset);
            shift_wipe_tower(&mut merged, offset);
            // The shifted wipe tower reaches the typed view too.
            resolved = crate::options::json_deserialize::deserialize_preset_config::<
                ProjectSettingsBuilder,
            >(merged.clone().into_object())
            .map_err(|error| {
                SliceError::InvalidInput(format!("merged project settings are invalid: {error}"))
            })?
            .resolve();
        }

        project.settings = resolved;
        project.documents.project_settings_raw = merged;
        project.initialize_cli_loaded_project_config(
            filament_count,
            full_fff_config.is_some() || project.documents.bbl_family_3mf,
        );
        Ok((project, preparation))
    }
}
