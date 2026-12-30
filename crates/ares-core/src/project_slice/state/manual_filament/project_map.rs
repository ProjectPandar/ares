use crate::{OrcaInt, Project};

pub(super) fn project_filament_map(project: &Project) -> Vec<OrcaInt> {
    let Some(value) = project.documents().project_settings_raw.get("filament_map") else {
        return Vec::new();
    };
    (0..value.len())
        .filter_map(|index| value.element(index)?.token()?.trim().parse::<i32>().ok())
        .map(OrcaInt)
        .collect()
}
