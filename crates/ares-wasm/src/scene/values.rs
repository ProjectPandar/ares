use ares_core::{Project, ProjectObject};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneVolumeFilaments {
    pub(crate) filament: Option<i32>,
    pub(crate) effective_filament: i32,
    /// The Color Painting's timestamp, to redraw changed paint (`GLVolume::simple_render`).
    pub(crate) paint_timestamp: u64,
}

/// Color Painting's used filaments (`update_used_filaments`) below the project's filament count.
pub(crate) fn used_filaments(project: &Project, object: &ProjectObject) -> Vec<i32> {
    object.used_filaments(project.settings().filament.gcode.filament_colour.0.len())
}

pub(crate) fn volume_filaments(
    object: &ProjectObject,
    volume: &ares_core::ProjectVolume,
) -> SceneVolumeFilaments {
    SceneVolumeFilaments {
        filament: volume.filament(),
        effective_filament: volume.effective_filament(object),
        paint_timestamp: volume.mmu_segmentation_timestamp(),
    }
}

#[derive(Serialize)]
pub(crate) struct SceneInstance {
    pub(super) id: [u32; 3],
    pub(super) printable: bool,
    pub(super) auto_drop: bool,
    pub(super) matrix: [f64; 16],
    pub(super) assemble_transform: [f64; 16],
    pub(super) assemble_offset: [f64; 3],
    pub(super) assemble_initialized: bool,
}

#[derive(Serialize)]
pub(crate) struct ScenePlate {
    pub(crate) id: u32,
    /// The plate's origin in the plater scene; plater sessions only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) origin: Option<[f64; 2]>,
    /// `PartPlate::is_locked`; plater sessions only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) locked: Option<bool>,
    pub(crate) instances: Vec<[u32; 3]>,
}
