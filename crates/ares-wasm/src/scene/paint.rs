//! Per-volume and per-object filament and paint metadata for scene and layout JSON.

use ares_core::{PaintChannel, Project, ProjectObject, ProjectVolume};
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SceneVolumeFilaments {
    pub(crate) filament: Option<i32>,
    pub(crate) effective_filament: i32,
    /// The painting's timestamp per channel, to redraw changed paint (`GLVolume::simple_render`).
    pub(crate) paint_timestamps: PaintTimestamps,
    pub(crate) texture_paint_timestamps: [u64; 8],
}

#[derive(Serialize, Default)]
pub(crate) struct PaintTimestamps {
    color: u64,
    support: u64,
    seam: u64,
    fuzzy: u64,
}

#[derive(Serialize, Default)]
pub(crate) struct PaintedChannels {
    color: bool,
    support: bool,
    seam: bool,
    fuzzy: bool,
}

fn paint_timestamps(volume: &ProjectVolume) -> PaintTimestamps {
    PaintTimestamps {
        color: volume.paint_timestamp(PaintChannel::Color),
        support: volume.paint_timestamp(PaintChannel::Support),
        seam: volume.paint_timestamp(PaintChannel::Seam),
        fuzzy: volume.paint_timestamp(PaintChannel::Fuzzy),
    }
}

pub(crate) fn painted_channels(object: &ProjectObject) -> PaintedChannels {
    PaintedChannels {
        color: object.is_painted(PaintChannel::Color),
        support: object.is_painted(PaintChannel::Support),
        seam: object.is_painted(PaintChannel::Seam),
        fuzzy: object.is_painted(PaintChannel::Fuzzy),
    }
}

pub(crate) fn texture_painted(object: &ProjectObject) -> [bool; 8] {
    std::array::from_fn(|slot| {
        object
            .volumes()
            .iter()
            .any(|volume| volume.is_texture_displacement_painted(slot))
    })
}

/// Color Painting's used filaments (`update_used_filaments`) below the project's filament count.
pub(crate) fn used_filaments(project: &Project, object: &ProjectObject) -> Vec<i32> {
    object.used_filaments(project.settings().filament.gcode.filament_colour.0.len())
}

pub(crate) fn volume_filaments(
    object: &ProjectObject,
    volume: &ProjectVolume,
) -> SceneVolumeFilaments {
    SceneVolumeFilaments {
        filament: volume.filament(),
        effective_filament: volume.effective_filament(object),
        paint_timestamps: paint_timestamps(volume),
        texture_paint_timestamps: std::array::from_fn(|slot| {
            volume.texture_displacement_timestamp(slot)
        }),
    }
}
