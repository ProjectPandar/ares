//! What `GLVolumeCollection::load_wipe_tower_preview` (`3DScene.cpp:988-1053`) draws on a plate.

use super::PlaterSession;
use super::arrange_job::{brim_slab, shell_box};
use super::slice_tower_fit::tower_config;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::DynamicPrintConfig;
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::get_at;
use crate::{ConfigOverrides, ProfileRequest, SliceError};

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
    /// Minimum and maximum of body and brim in tower coordinates, before the rotation.
    pub bounds: [[f64; 2]; 2],
}

fn tower_inputs(
    project: &crate::project::Project,
) -> Result<(DynamicPrintConfig, bool), SliceError> {
    let config = tower_config(project, None)?;
    let is_bbl = crate::print::validate::project_is_bbl(
        project.settings(),
        &project.documents().project_settings_raw,
        None,
    )?;
    Ok((config, is_bbl))
}

fn brim_points(poly: crate::geometry::Polygon) -> Vec<[f64; 2]> {
    poly.points()
        .iter()
        .map(|p| {
            [
                f64::from(p.x() as f32 * 1e-6),
                f64::from(p.y() as f32 * 1e-6),
            ]
        })
        .collect()
}

impl PlaterSession {
    /// Preview inputs as the next slice composes them, from option overrides.
    pub fn prime_tower_previews_with_overrides(
        &self,
        overrides: &ConfigOverrides,
    ) -> Result<Vec<PrimeTowerPreview>, SliceError> {
        self.with_session_project(overrides, |project| {
            let (config, is_bbl) = tower_inputs(project)?;
            self.previews_with_inputs(config, is_bbl)
        })
    }

    /// Preview inputs as the next slice composes them, from selected presets.
    pub fn prime_tower_previews_with_profiles<'a>(
        &self,
        request: impl ProfileRequest<'a>,
    ) -> Result<Vec<PrimeTowerPreview>, SliceError> {
        self.with_profile_project(request, |project| {
            let (config, is_bbl) = tower_inputs(project)?;
            self.previews_with_inputs(config, is_bbl)
        })
    }

    pub fn prime_tower_previews(&self) -> Result<Vec<PrimeTowerPreview>, SliceError> {
        let (config, is_bbl) = tower_inputs(&self.project)?;
        self.previews_with_inputs(config, is_bbl)
    }

    fn previews_with_inputs(
        &self,
        config: DynamicPrintConfig,
        is_bbl: bool,
    ) -> Result<Vec<PrimeTowerPreview>, SliceError> {
        let zones = self.plates.imex_zones(&self.project, &config);
        let mut positions = self.tower_positions();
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
            let width = footprint.width as f32;
            let depth = footprint.depth as f32;
            let footprint_height = footprint.height as f32;
            let height = if footprint_height == 0.0 {
                0.1_f32
            } else {
                footprint_height
            };
            let filaments =
                self.plates
                    .plate_extruders(plate, (&self.project, &config, &zones), true)?;
            let origin = self.plates.plates[plate].origin;
            let pos = [
                (f64::from(get_at(&positions.0, plate) as f32) + origin[0]) as f32 as f64,
                (f64::from(get_at(&positions.1, plate) as f32) + origin[1]) as f32 as f64,
            ];
            let brim = brim_slab(
                &config,
                (width, depth, height),
                footprint.brim_width as f32,
                is_bbl,
            );
            let (min, max) = shell_box([width, depth], brim.as_ref());
            out.push(PrimeTowerPreview {
                plate,
                position: pos,
                rotation: config.option("wipe_tower_rotation_angle").float(),
                size: [f64::from(width), f64::from(depth), f64::from(height)],
                filaments,
                brim: brim.map(brim_points),
                bounds: [min.map(f64::from), max.map(f64::from)],
            });
        }
        Ok(out)
    }
}
