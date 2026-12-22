use crate::{
    PrinterSelection,
    presets::VendorProfiles,
    runner::{CaseInputs, OrcaRunner},
};
use serde_json::Map;

#[path = "stock_presets/config_numeric_prefix.rs"]
mod config_numeric_prefix;
#[path = "stock_presets/elegoo_m6211.rs"]
mod elegoo_m6211;
#[path = "stock_presets/imex_physical_extruder_map.rs"]
mod imex_physical_extruder_map;
#[path = "stock_presets/mainstream.rs"]
mod mainstream;
#[path = "stock_presets/ratrig_combine_infill.rs"]
mod ratrig_combine_infill;
#[path = "stock_presets/support_layer_state.rs"]
mod support_layer_state;
#[path = "stock_presets/sweep.rs"]
mod sweep;
#[path = "stock_presets/tests.rs"]
mod tests;
#[path = "stock_presets/timelapse.rs"]
mod timelapse;
#[path = "stock_presets/tiq8_shrinkage.rs"]
mod tiq8_shrinkage;
#[path = "stock_presets/tree_support_placeable_stdout.rs"]
mod tree_support_placeable_stdout;

fn export(
    runner: &OrcaRunner,
    profiles: &VendorProfiles,
    selection: &PrinterSelection,
    model: &std::path::Path,
) -> Result<crate::runner::ExportedCase, String> {
    let machine = profiles.machine(&selection.printer)?;
    let process = profiles.process(&selection.process)?;
    let filaments = selection
        .filaments
        .iter()
        .map(|name| profiles.filament(name))
        .collect::<Result<Vec<_>, _>>()?;
    let label = format!("stock/{}/{}", selection.vendor, selection.printer);
    runner
        .export_case(
            &CaseInputs {
                label: &label,
                machine: &machine,
                process: &process,
                filaments: &filaments,
            },
            &Map::new(),
            model,
        )
        .map_err(|error| error.to_string())
}
