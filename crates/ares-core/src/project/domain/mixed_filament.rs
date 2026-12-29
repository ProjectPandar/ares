use crate::{
    Project, SliceError, filament_mixer,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

fn mixed_slots(raw: &ProjectSettingsRaw) -> Vec<bool> {
    let flags = raw.get("filament_is_mixed").map_or(0, RawConfigValue::len);
    (0..flags)
        .map(|slot| crate::options::slot_is_mixed(raw, slot))
        .collect()
}

/// `OrcaSlicer.cpp:4229-4240`.
pub(crate) fn check_mixed_load_raw(
    raw: &ProjectSettingsRaw,
    filament_count: usize,
) -> Result<(), SliceError> {
    let is_mixed = mixed_slots(raw);
    if let Some(slot) =
        filament_mixer::first_mixed_slot_without_own_filament(&is_mixed, filament_count)
    {
        return Err(SliceError::MixedFilamentInvalid {
            plate_index: 0,
            missing_slot: Some((slot + 1, filament_count)),
        });
    }
    Ok(())
}

/// `OrcaSlicer.cpp:4229-4240` over the loaded project settings.
pub(crate) fn check_mixed_load(project: &Project, filament_count: usize) -> Result<(), SliceError> {
    check_mixed_load_raw(&project.documents().project_settings_raw, filament_count)
}

/// Original `filament_count` and `inherits_group` length before load padding.
pub(crate) fn embedded_mixed_metadata(raw: &ProjectSettingsRaw) -> (usize, Option<usize>) {
    (
        raw.get("filament_settings_id")
            .map_or(0, RawConfigValue::len),
        raw.get("inherits_group").map(RawConfigValue::len),
    )
}

/// `OrcaSlicer.cpp:1854`: the independent `inherits_group` size warning.
pub(crate) fn inherits_group_warning(
    filament_count: usize,
    entries: Option<usize>,
) -> Option<String> {
    let entries = entries?;
    (entries != filament_count + 2).then(|| {
        format!(
            "Warning: inherits_group has {entries} entries, expected {} for {filament_count} filaments\n",
            filament_count + 2
        )
    })
}
