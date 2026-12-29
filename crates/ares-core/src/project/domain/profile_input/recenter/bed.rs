//! Saved CLI bed capture and one-shot recentering.

use super::super::Project;
use super::{
    ChangedBed, exclusion_span_or_zero, point_pairs, recenter_changed_bed, recenter_shrunk_bed,
    saved_bed_size,
};
use crate::SliceError;
use crate::project::raw_settings::ProjectSettingsRaw;

fn point_bounds(points: &[(f64, f64)]) -> ([f64; 2], [f64; 2]) {
    let mut min = (f64::INFINITY, f64::INFINITY);
    let mut max = (f64::NEG_INFINITY, f64::NEG_INFINITY);
    for &(x, y) in points {
        min = (min.0.min(x), min.1.min(y));
        max = (max.0.max(x), max.1.max(y));
    }
    ([min.0, min.1], [max.0, max.1])
}

#[derive(Clone, Debug)]
pub(crate) struct SavedCliBed {
    size: [i32; 3],
    shape: crate::project::plate_bounds::Shape,
    exclusion: Vec<(f64, f64)>,
    /// `OrcaSlicer.cpp:4699`: only plates that come from the file are moved.
    has_plates: bool,
    clearance: [f32; 3],
    translate_old: bool,
}

impl Project {
    /// Apply the CLI saved-project bed recentering once, against the bed read
    /// from the file when the project was opened (`OrcaSlicer.cpp:1900-1921,
    /// 4377-4443,4602-4713`). Later calls are no-ops because the captured bed
    /// is consumed here.
    pub(crate) fn recenter_cli_once(
        mut self,
        plate: Option<u32>,
        enable_timelapse: bool,
    ) -> Result<Self, SliceError> {
        let Some(bed) = self.cli_saved_bed.take() else {
            return Ok(self);
        };
        if !self.documents().cli_bbl_3mf {
            return Ok(self);
        }
        self.cli_clearance_changed = bed.clearance_changed(&self);
        self.capture_wipe_tower_lengths();
        self = bed.recenter(self, plate, enable_timelapse)?;
        Ok(self)
    }

    /// Apply CLI bed recentering and config validation (`OrcaSlicer.cpp:4277-4284,4602-4714`)
    /// to an already-refreshed saved project before inspection/info output.
    pub fn prepare_cli_saved(mut self, enable_timelapse: bool) -> Result<Self, SliceError> {
        self = self.recenter_cli_once(None, enable_timelapse)?;
        self.settings()
            .validate_loaded_config(&self.documents().project_settings_raw, true)?;
        Ok(self)
    }

    /// `OrcaSlicer.cpp:1899-1921`: the bed `raw` describes before presets merge into it.
    pub(crate) fn capture_cli_refresh_bed(&self, raw: &ProjectSettingsRaw) -> Option<SavedCliBed> {
        self.documents.cli_bbl_3mf.then(|| {
            let size = saved_bed_size(raw);
            let shape = raw
                .get("printable_area")
                .map(point_pairs)
                .filter(|points| points.len() >= 4)
                .map_or(([0.0, 0.0], [size[0], size[1]]), |points| {
                    point_bounds(&points)
                });
            SavedCliBed {
                size: size.map(|extent| extent as i32),
                shape,
                exclusion: raw
                    .get("bed_exclude_area")
                    .map_or_else(Vec::new, point_pairs),
                has_plates: !self.plates.is_empty(),
                clearance: self.saved_clearance(),
                translate_old: self.is_pre_1_5_9_project(),
            }
        })
    }
}

impl SavedCliBed {
    /// OrcaSlicer.cpp:4414–4443,5329–5341: other clearances matter only on the same bed.
    pub(crate) fn clearance_changed(&self, project: &Project) -> bool {
        let printer = &project.settings().printer.remaining;
        let (width, depth) = crate::project::plate_dimensions(project.settings());
        let [old_width, old_depth, old_height] = self.size;
        let kept = |old: i32, new: i32| old == 0 || old == new;
        let exclusion = &printer.bed_exclude_area.0;
        kept(old_width, width)
            && kept(old_depth, depth)
            && old_height <= printer.printable_height.0 as i32
            && (exclusion.is_empty()
                || exclusion
                    .iter()
                    .map(|p| (p.x, p.y))
                    .eq(self.exclusion.iter().copied()))
            && project.clearance_differs(self.clearance)
    }

    /// The plate size, when the file names all of it.
    pub(crate) fn plate_size(&self) -> Option<[i32; 3]> {
        self.size
            .iter()
            .all(|extent| *extent > 0)
            .then_some(self.size)
    }

    pub(crate) fn recenter(
        self,
        mut project: Project,
        plate: Option<u32>,
        enable_timelapse: bool,
    ) -> Result<Project, SliceError> {
        crate::project::load::supply_wipe_tower_defaults(
            &mut project.documents.project_settings_raw,
        );
        let (width, depth) = crate::project::plate_dimensions(project.settings());
        let dimensions = [
            width,
            depth,
            project.settings().printer.remaining.printable_height.0 as i32,
        ];
        let mut old = self.size;
        for (saved, current) in old.iter_mut().zip(dimensions) {
            if *saved == 0 {
                *saved = current;
            }
        }
        if old.into_iter().any(|extent| extent <= 0) {
            return Ok(project);
        }
        let exclusion = &project.settings().printer.remaining.bed_exclude_area.0;
        let has_exclusion = !exclusion.is_empty();
        let same_exclusion = exclusion.iter().map(|p| (p.x, p.y)).eq(self.exclusion);
        let exclude = exclusion_span_or_zero(exclusion);
        let (mut project, pre_bounds) = super::old_grid::apply_if_needed(
            project,
            self.translate_old,
            (old, dimensions),
            self.shape,
            (plate, has_exclusion && !same_exclusion, enable_timelapse),
        )?;
        if old != dimensions {
            return recenter_changed_bed(
                project,
                (old, self.shape),
                ChangedBed {
                    new: dimensions,
                    exclusion: exclude,
                    has_plates: self.has_plates,
                    pre_bounds,
                },
                enable_timelapse,
                plate,
            );
        }
        if !has_exclusion || same_exclusion {
            return Ok(project);
        }
        let bed = [dimensions[0], dimensions[1]];
        project.cli_plate_placement = crate::project::CliPlatePlacement::Translated;
        if !self.has_plates {
            return Ok(project);
        }
        project.prepare_import_scope(plate);
        recenter_shrunk_bed(
            project,
            (dimensions, self.shape),
            bed,
            exclude,
            (enable_timelapse, pre_bounds),
        )
    }
}
