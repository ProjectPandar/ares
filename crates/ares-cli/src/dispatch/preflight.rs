use super::{DirectSliceArgs, invalid};
use crate::failure::CliFailure;
use std::path::Path;

pub(super) fn loading(direct: &mut DirectSliceArgs, report: &Path) -> Result<(), CliFailure> {
    let preset_count = crate::direct_stl::filament_ids::preset_count(direct);
    let first_3mf = direct.inputs.first().is_some_and(|input| {
        input
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("3mf"))
    });
    for (index, input) in direct.inputs.iter().enumerate() {
        if !input.exists() {
            return Err(CliFailure::missing_input(
                input,
                #[cfg(target_os = "linux")]
                report,
            ));
        }
        if index == 0
            && first_3mf
            && (!direct.clone_objects.is_empty() || !direct.load_filament_ids.is_empty())
        {
            return Err(invalid(direct, String::new()));
        }
        if let Some(&id) = direct.load_filament_ids.get(index)
            && id > 0
            && id as usize > preset_count
        {
            direct.diagnostics.error(format_args!(
                "invalid filament_id {} at index {}, max {}",
                id,
                index + 1,
                preset_count
            ));
            return Err(invalid(direct, String::new()));
        }
        if let Some(&count) = direct.clone_objects.get(index)
            && count > 512
        {
            direct.diagnostics.error(format_args!(
                "invalid clone count {} at index {}, max 512",
                count,
                index + 1
            ));
            return Err(invalid(direct, String::new()));
        }
    }
    if direct.load_settings.is_some() || direct.load_filaments.is_some() {
        let settings = direct.load_settings.clone().unwrap_or_default();
        let filaments = direct.load_filaments.clone().unwrap_or_default();
        let mut ctx = crate::preset_sources::PresetReadContext::new(
            direct.datadir.as_deref(),
            report,
            Some(&mut direct.diagnostics),
            None,
        );
        crate::preset_sources::read_setting_files(&settings, &mut ctx)?;
        let mut technology = None;
        crate::preset_sources::read_filament_files(&filaments, &mut technology, &mut ctx)?;
    }
    Ok(())
}
