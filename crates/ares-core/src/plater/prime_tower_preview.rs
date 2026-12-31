//! What `GLVolumeCollection::load_wipe_tower_preview` (`3DScene.cpp:988-1053`) draws on a plate.

use super::PlaterSession;
use super::arrange_job::brim_slab;
use super::slice_tower_fit::tower_config;
use crate::SliceError;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;

/// What `GLVolumeCollection::load_wipe_tower_preview` (`3DScene.cpp:988-1053`) draws on a plate.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct PrimeTowerPreview {
    pub plate: usize,
    /// Clamped `wipe_tower_x/y` plus the plate's origin.
    pub position: [f64; 2],
    pub rotation: f64,
    /// Width, depth, height (0 becomes 0.1).
    pub size: [f64; 3],
    /// `get_extruders(true)`, 1-based: one slab of `depth / len` along y each.
    pub filaments: Vec<i32>,
    /// Outline of the 0.2 mm brim slab in tower coordinates, mm.
    pub brim: Option<Vec<[f64; 2]>>,
}

impl PlaterSession {
    pub fn prime_tower_previews(&self) -> Result<Vec<PrimeTowerPreview>, SliceError> {
        let config: DynamicPrintConfig = tower_config(&self.project, None)?;
        let zones = self.plates.imex_zones(&self.project, &config);
        let mut positions = self.tower_positions();
        let is_bbl = crate::print::validate::project_is_bbl(
            self.project.settings(),
            &self.project.documents().project_settings_raw,
            None,
        )?;
        let mut out = Vec::new();
        for plate in 0..self.plates.plates.len() {
            let Some(footprint) =
                self.tower_on_plate(plate, (&config, &zones), &mut positions, None)?
            else {
                continue;
            };
            if footprint.depth < 0.01 {
                continue;
            }
            let height = if footprint.height == 0.0 {
                0.1
            } else {
                footprint.height
            };
            let filaments =
                self.plates
                    .plate_extruders(plate, (&self.project, &config, &zones), true)?;
            let origin = self.plates.plates[plate].origin;
            let pos = [
                positions.0[plate] + origin[0],
                positions.1[plate] + origin[1],
            ];
            let brim = brim_slab(
                &config,
                (footprint.width, footprint.depth, height),
                footprint.brim_width,
                is_bbl,
            )
            .map(|poly| {
                poly.points()
                    .iter()
                    .map(|p| [p.x() as f64 * 1e-6, p.y() as f64 * 1e-6])
                    .collect()
            });
            out.push(PrimeTowerPreview {
                plate,
                position: pos,
                rotation: config.option("wipe_tower_rotation_angle").float(),
                size: [footprint.width, footprint.depth, height],
                filaments,
                brim,
            });
        }
        Ok(out)
    }
}
