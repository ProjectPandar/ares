//! The prime tower fit of a plain slice (`OrcaSlicer.cpp:6480–6512`, `CLI::run`):
//! the plate's stored position passes through `estimate_wipe_tower_polygon` before anything is
//! sliced. See `docs/architecture/slice-wipe-tower-fit-spec.md`.

use super::arrange_job::{TowerPositions, plate_sequence, set_at};
use super::plate_list::{BoundingBox, Relocation, Towers};
use super::session::SessionInput;
use super::{PlaterEdits, PlaterSession, TowerMoveNotice};
use crate::options::{ProcessPrintSequence, flush_matrix::PreparationContext};
use crate::project_slice::gcode_emit::wipe_tower_estimate::config::{DynamicPrintConfig, get_at};
use crate::{ConfigOverrides, Project, ProjectSettings, SliceError};

/// `EPSILON` (`libslic3r.h`).
const EPSILON: f64 = 1e-4;

/// The CLI tower config from the batch flush-matrix preparation; one builder is shared by the
/// slice-time fit and the CLI arranger.
pub(in crate::plater) fn prepared_tower_config(
    project: &Project,
    preparation: Option<(&PreparationContext, &ConfigOverrides)>,
) -> Result<DynamicPrintConfig, SliceError> {
    let prepared = preparation
        .map(|(context, overrides)| {
            crate::project::effective_config::phases::prepared_source(project, context, overrides)
        })
        .transpose()?;
    tower_config(project, prepared.as_ref())
}

/// `project` with the tower of the plate a slice of `plate` prints fitted to that plate. Ares
/// slices one plate per call, so only that plate's entry is fitted.
pub(crate) fn fit_slice_wipe_tower(
    project: Project,
    plate: Option<u32>,
    preparation: Option<(&PreparationContext, &ConfigOverrides)>,
) -> Result<Project, SliceError> {
    let settings = project.settings();
    if settings.printer.remaining.belt_printer.0 || !settings.process.print.enable_prime_tower.0 {
        return Ok(project);
    }
    let config = prepared_tower_config(&project, preparation)?;
    let plate = plate.unwrap_or_else(|| project.first_plate_id());
    // `select_plate` reports a plate the project does not have.
    let Some(index) = project.plates().iter().position(|p| p.id() == plate) else {
        return Ok(project);
    };
    let mut session = PlaterSession::with_project(Vec::new(), project);
    if let Some((x, y)) = session.fitted_positions(index, &config)? {
        session.project.apply_plater_edits(&PlaterEdits {
            wipe_tower: Some((x, y)),
            ..PlaterEdits::NONE
        });
    }
    Ok(session.project)
}

/// Shrink-2 measures towers on the saved plate grid with the refreshed config and bed shape.
pub(crate) fn cli_shrink_tower_bounds(
    project: Project,
    [width, depth, height]: [i32; 3],
    bounds: &[Option<BoundingBox>],
    enable_timelapse: bool,
) -> Result<(Project, Vec<Option<BoundingBox>>), SliceError> {
    let config = tower_config(&project, None)?;
    // OrcaSlicer.cpp:4303–4306: the enum alone does not enable smooth timelapse.
    let smooth_timelapse = enable_timelapse && config.option("timelapse_type").key() == "1";
    let session = PlaterSession::from_source_with_grid(
        SessionInput::Bytes(Vec::new()),
        project,
        (width, depth),
        height,
    );
    let bounds = session.cli_tower_bounds(&config, bounds.iter().copied(), smooth_timelapse)?;
    Ok((session.project, bounds))
}

pub(in crate::plater) fn tower_config(
    project: &Project,
    prepared: Option<&ProjectSettings>,
) -> Result<DynamicPrintConfig, SliceError> {
    let mut config = DynamicPrintConfig::new(prepared.unwrap_or_else(|| project.settings()))?;
    let raw = &project.documents().project_settings_raw;
    for key in ["filament_is_mixed", "filament_mixed_components"] {
        if let Some(value) = raw.get(key)
            && let Some(token) = value.option_token(key).map_err(SliceError::InvalidInput)?
        {
            config.set_deserialize_strict(key, &token)?;
        }
    }
    Ok(config)
}

impl PlaterSession {
    fn cli_tower_bounds(
        &self,
        config: &DynamicPrintConfig,
        bounds: impl IntoIterator<Item = Option<BoundingBox>>,
        smooth_timelapse: bool,
    ) -> Result<Vec<Option<BoundingBox>>, SliceError> {
        let (x, y) = self.tower_positions();
        let zones = self.plates.imex_zones(&self.project, config);
        let towers = Towers {
            plates: &self.plates,
            project: &self.project,
            config,
            positions: (&x, &y),
            zones: &zones,
        };
        bounds
            .into_iter()
            .enumerate()
            .map(|(index, bounds)| match bounds {
                Some(bounds) => {
                    self.merge_cli_tower_bounds(index, &towers, bounds, smooth_timelapse)
                }
                None => Ok(None),
            })
            .collect()
    }

    fn merge_cli_tower_bounds(
        &self,
        index: usize,
        towers: &Towers<'_>,
        (mut min, mut max): BoundingBox,
        smooth_timelapse: bool,
    ) -> Result<Option<BoundingBox>, SliceError> {
        let (x, y) = towers.positions;
        // OrcaSlicer.cpp:4544–4571: belt and anchors precede the plate eligibility checks.
        if towers.project.settings().printer.remaining.belt_printer.0
            || x.is_empty()
            || y.is_empty()
        {
            return Ok(None);
        }
        let config = towers.config;
        let valid_count = self.printable_instance_size(index, (config, towers.zones))?;
        if valid_count == 0 {
            return Ok(None);
        }
        if self.prints_by_object(index, config) && valid_count > 1 {
            return Ok(None);
        }
        let extruders =
            self.plates
                .plate_extruders_under_cli(index, (towers.project, config), true);
        if extruders.len() <= 1 && !smooth_timelapse {
            return Ok(None);
        }
        let footprint = towers.footprint(index, extruders.len(), false)?;
        if footprint.width < EPSILON || footprint.depth < EPSILON {
            return Ok(None);
        }
        // `plate_obj_size_info_t` stores the anchor and extent as floats, before the double bbox merge.
        let [x, y, width, depth, brim] = [
            get_at(x, index),
            get_at(y, index),
            footprint.width,
            footprint.depth,
            footprint.brim_width,
        ]
        .map(|value| f64::from(value as f32));
        let [origin_x, origin_y] = self.plates.plate_origin(index);
        min[0] = min[0].min(origin_x + x - brim);
        min[1] = min[1].min(origin_y + y);
        max[0] = max[0].max(origin_x + x + width + brim);
        max[1] = max[1].max(origin_y + y + depth);
        Ok(Some((min, max)))
    }

    fn prints_by_object(&self, index: usize, config: &DynamicPrintConfig) -> bool {
        plate_sequence(&self.project, &self.plates, index).map_or_else(
            || config.option("print_sequence").key() == "by object",
            |sequence| sequence == ProcessPrintSequence::ByObject,
        )
    }

    /// `GLCanvas3D::reload_scene` (`GLCanvas3D.cpp:3597-3664`): refit every plate's stored
    /// tower position in the session's project config when the scene is loaded or changes.
    pub fn reload_wipe_tower_positions(&mut self) -> Result<(), SliceError> {
        let settings = self.project.settings();
        let filaments = settings.filament.gcode.filament_colour.0.len();
        let need = settings.process.print.timelapse_type == crate::ProcessTimelapseType::Smooth
            || settings.process.gcode.enable_wrapping_detection.0;
        if settings.printer.remaining.belt_printer.0
            || !settings.process.print.enable_prime_tower.0
            || !(need || filaments > 1)
        {
            return Ok(());
        }
        let key = self.tower_fit_key()?;
        if self.tower_fit_key == Some(key) {
            return Ok(());
        }
        let mut notices = Vec::new();
        let fitted = self.reloaded_tower_positions_inner(Some(&mut notices))?;
        if fitted != self.tower_positions() {
            self.wipe_tower = Some(fitted);
        }
        self.tower_move_notices.extend(notices);
        self.tower_fit_key = Some(self.tower_fit_key()?);
        Ok(())
    }

    fn tower_fit_key(&self) -> Result<u64, SliceError> {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let entries = crate::options::collect_config_entries_tolerant(self.project.settings())
            .map_err(|error| SliceError::InvalidInput(error.to_string()))?;
        for entry in entries {
            entry.key.hash(&mut hasher);
            entry.token.hash(&mut hasher);
            entry.is_nil.hash(&mut hasher);
        }
        for plate in &self.plates.plates {
            plate.origin[0].to_bits().hash(&mut hasher);
            plate.origin[1].to_bits().hash(&mut hasher);
            for &(object, instance) in &plate.instances {
                object.hash(&mut hasher);
                instance.hash(&mut hasher);
            }
        }
        for (index, object) in self.project.objects().iter().enumerate() {
            object.id().hash(&mut hasher);
            for instance in object.instances() {
                format!("{:?}", instance.transform()).hash(&mut hasher);
            }
            for (key, value) in self.project.object_options(index) {
                key.hash(&mut hasher);
                value.hash(&mut hasher);
            }
            format!("{:?}", object.layer_height_profile()).hash(&mut hasher);
            format!("{:?}", object.layer_config_ranges()).hash(&mut hasher);
            for volume in object.volumes() {
                volume.id().hash(&mut hasher);
                format!("{:?}", volume.volume_type()).hash(&mut hasher);
                format!("{:?}", volume.transform()).hash(&mut hasher);
                format!("{:?}", volume.region_overrides()).hash(&mut hasher);
                volume.mmu_segmentation_timestamp().hash(&mut hasher);
            }
        }
        format!(
            "{:?} {:?} {:?}",
            self.filament_edits, self.slot_changes, self.slot_remaps
        )
        .hash(&mut hasher);
        for values in [self.tower_positions().0, self.tower_positions().1] {
            for value in values {
                value.to_bits().hash(&mut hasher);
            }
        }
        Ok(hasher.finish())
    }

    fn reloaded_tower_positions_inner(
        &self,
        notices: Option<&mut Vec<crate::plater::TowerMoveNotice>>,
    ) -> Result<TowerPositions, SliceError> {
        let config = tower_config(&self.project, None)?;
        let zones = self.plates.imex_zones(&self.project, &config);
        let mut positions = self.tower_positions();
        self.shown_towers((&config, &zones), &mut positions, notices)?;
        Ok(positions)
    }

    /// Drains prime-tower relocation notices queued by the last reload.
    pub fn take_tower_move_notices(&mut self) -> Vec<TowerMoveNotice> {
        std::mem::take(&mut self.tower_move_notices)
    }

    /// Edits for a session slice/save, carrying the reload-fitted tower positions.
    pub(in crate::plater) fn edits_with_reloaded_towers(&self) -> Result<PlaterEdits, SliceError> {
        let mut edits = self.edits();
        let base = self.tower_positions();
        let fitted = self.reloaded_tower_positions_inner(None)?;
        if fitted != base {
            edits.wipe_tower = Some(fitted);
        }
        Ok(edits)
    }

    /// The `wipe_tower_x`/`wipe_tower_y` vectors with the plate's entry fitted, or `None` for a
    /// plate the fit leaves alone.
    fn fitted_positions(
        &self,
        index: usize,
        config: &DynamicPrintConfig,
    ) -> Result<Option<TowerPositions>, SliceError> {
        let zones = self.plates.imex_zones(&self.project, config);
        if self.prints_by_object(index, config)
            && self.printable_instance_size(index, (config, &zones))? > 1
        {
            return Ok(None);
        }
        let (mut x, mut y) = self.tower_positions();
        let towers = Towers {
            plates: &self.plates,
            project: &self.project,
            config,
            positions: (&x, &y),
            zones: &zones,
        };
        // A plate that prints no tower: one filament and neither smooth timelapse, wrapping
        // detection nor a raft.
        let footprint = towers.footprint(index, 0, false)?;
        if footprint.width < EPSILON || footprint.depth < EPSILON {
            return Ok(None);
        }
        let (_, fitted, _) =
            towers.polygon((index, index), 0, false, Some(&mut Relocation::default()))?;
        set_at(&mut x, index, fitted[0]);
        set_at(&mut y, index, fitted[1]);
        Ok(Some((x, y)))
    }
}
