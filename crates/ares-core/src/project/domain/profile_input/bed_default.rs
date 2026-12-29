use crate::{
    ConfigOverrides, ProjectBedType,
    project::raw_settings::{ProjectSettingsRaw, RawConfigValue},
};

/// `OrcaSlicer.cpp:3374-3395`: the printer default replaces machine and
/// unnamed-project values; the process file and the command line come later.
pub(super) fn apply(
    raw: &mut ProjectSettingsRaw,
    bed: Option<ProjectBedType>,
    process_sets_bed_type: bool,
    overrides: &ConfigOverrides,
    embedded_printer_empty: bool,
) -> Option<ProjectBedType> {
    let bed = bed?;
    if process_sets_bed_type
        || overrides.contains_key("curr_bed_type")
        || overrides.preset_bundle_error().is_some()
        || !embedded_printer_empty
    {
        return None;
    }
    raw.insert(
        "curr_bed_type".to_owned(),
        RawConfigValue::Text(bed.as_str().to_owned()),
    );
    Some(bed)
}
