//! Saved CLI bed capture and one-shot recentering.

use super::super::{Project, bed_center_offset};
use super::{
    ChangedBed, SharedCenter, exclusion_center, exclusion_span_or_zero, point_pairs,
    recenter_changed_bed, recenter_shrunk_bed, saved_bed_size, translate_plate,
};
use crate::SliceError;
use crate::plater::cli_recenter_bounds;
use crate::project::raw_settings::ProjectSettingsRaw;

#[derive(Clone, Debug)]
pub(crate) struct SavedCliBed {
    size: [i32; 3],
    exclusion: Vec<(f64, f64)>,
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
        if !self.documents().bbl_family_3mf {
            return Ok(self);
        }
        self = bed.recenter(self, plate, enable_timelapse)?;
        Ok(self)
    }

    /// `OrcaSlicer.cpp:1899-1921`: the bed `raw` describes before presets merge into it.
    pub(crate) fn capture_cli_refresh_bed(&self, raw: &ProjectSettingsRaw) -> Option<SavedCliBed> {
        self.documents.bbl_family_3mf.then(|| SavedCliBed {
            size: saved_bed_size(raw).map(|extent| extent as i32),
            exclusion: raw
                .get("bed_exclude_area")
                .map_or_else(Vec::new, point_pairs),
            translate_old: super::old_grid::should_translate(self, raw),
        })
    }
}

impl SavedCliBed {
    pub(crate) fn recenter(
        self,
        project: Project,
        plate: Option<u32>,
        enable_timelapse: bool,
    ) -> Result<Project, SliceError> {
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
            (plate, has_exclusion && !same_exclusion, enable_timelapse),
        )?;
        if old != dimensions {
            return recenter_changed_bed(
                project,
                old,
                ChangedBed {
                    new: dimensions,
                    exclusion: exclude,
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
        if project.plates.len() == 1 {
            project.cli_plate_placement = crate::project::CliPlatePlacement::Translated;
            let (mut project, bounds) = cli_recenter_bounds(project)?;
            if let Some(bounds) = bounds {
                let shared = SharedCenter::from_project(&project, bed);
                let center = exclusion_center(bed, exclude, bounds, &shared);
                translate_plate(&mut project, bed_center_offset(center, bounds));
            }
            return Ok(project);
        }
        project.cli_plate_placement = crate::project::CliPlatePlacement::Translated;
        project.prepare_import_scope(plate);
        recenter_shrunk_bed(
            project,
            dimensions,
            bed,
            exclude,
            (enable_timelapse, pre_bounds),
        )
    }
}
