use crate::{
    SliceError,
    project::{
        ProjectPreset, ProjectPresetKind,
        raw_settings::{ProjectSettingsRaw, RawConfigValue},
    },
};

pub(super) fn append_auto_process_preset(
    project_presets: &mut Vec<ProjectPreset>,
    merged: &ProjectSettingsRaw,
    (auto_process, current_process_name, switch_system_name): (bool, &str, Option<&str>),
) -> Result<(), SliceError> {
    if !auto_process {
        return Ok(());
    }
    let name = merged
        .get("print_settings_id")
        .and_then(RawConfigValue::token)
        .unwrap_or_default();
    if let Some(existing) = project_presets.iter().find(|preset| {
        preset.kind == ProjectPresetKind::Print && preset.name == current_process_name
    }) {
        let new_name = format!("{}(auto)", existing.name);
        let bytes = crate::project::export::append_auto_process_preset(
            &existing.bytes,
            &new_name,
            switch_system_name.unwrap_or_default(),
        )?;
        project_presets.push(ProjectPreset {
            kind: ProjectPresetKind::Print,
            name: new_name,
            bytes,
        });
        return Ok(());
    }
    let compatible = merged
        .get("print_compatible_printers")
        .cloned()
        .unwrap_or_else(|| RawConfigValue::List(Vec::new()));
    let inherits = merged
        .get("inherits")
        .and_then(RawConfigValue::token)
        .unwrap_or_default();
    let bytes =
        crate::project::export::write_process_preset(merged, &name, &compatible, &inherits)?;
    project_presets.push(ProjectPreset {
        kind: ProjectPresetKind::Print,
        name,
        bytes,
    });
    Ok(())
}
