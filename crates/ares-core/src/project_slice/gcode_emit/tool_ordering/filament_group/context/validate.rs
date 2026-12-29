use super::super::super::super::export_started;
use super::{Inventory, apply_raw_options};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::{ProjectSettings, SliceError};

pub(crate) fn validate_auto_nozzle_inventory(
    settings: &ProjectSettings,
    raw: &crate::project::raw_settings::ProjectSettingsRaw,
    plate_index: u32,
) -> Result<(), SliceError> {
    let mut config = DynamicPrintConfig::new(settings)?;
    apply_raw_options(raw, &mut config)?;
    let maxima = config
        .option("extruder_max_nozzle_count")
        .ints()
        .iter()
        .map(|count| usize::try_from(*count).expect("validated nozzle count"))
        .collect::<Vec<_>>();
    let heads = settings.project.print.nozzle_diameter.0.len();
    let nominal_volumes = std::array::from_fn(|head| {
        settings
            .project
            .gcode
            .nozzle_volume_type
            .0
            .get(head)
            .copied()
            .unwrap_or_default()
    });
    let inventory = Inventory::resolve(&config, nominal_volumes, &maxima, heads);
    if inventory
        .expand(&settings.project.print.nozzle_diameter)
        .is_empty()
    {
        return Err(SliceError::slicing(
            settings,
            plate_index,
            "No valid nozzle found. Please check nozzle count.",
            export_started(settings),
        ));
    }
    Ok(())
}
