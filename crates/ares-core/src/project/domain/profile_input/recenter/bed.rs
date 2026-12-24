//! Saved CLI bed capture and one-shot recentering.

use super::super::{Project, bed_center_offset};
use super::{
    ChangedBed, SharedCenter, exclusion_center, exclusion_span_or_zero, recenter_changed_bed,
    recenter_shrunk_bed, translate_plate,
};
use crate::SliceError;
use crate::plater::cli_recenter_bounds;
use crate::project::raw_settings::{ProjectSettingsRaw, RawConfigValue};

#[derive(Clone, Debug)]
pub(crate) struct SavedCliBed {
    size: [i32; 3],
    exclusion: Vec<(f64, f64)>,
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

    pub(crate) fn capture_cli_refresh_bed(
        &self,
        saved_raw: Option<&ProjectSettingsRaw>,
    ) -> Option<SavedCliBed> {
        if !self.documents.bbl_family_3mf {
            return None;
        }
        let saved = |key| saved_raw.is_some_and(|raw| raw.contains_key(key));
        let settings = self.settings();
        let printer = &settings.printer.remaining;
        let (width, depth) = if printer.printable_area.0.len() >= 4 {
            crate::project::plate_dimensions(settings)
        } else {
            (0, 0)
        };
        let height = if saved("printable_height") {
            printer.printable_height.0 as i32
        } else {
            0
        };
        let exclusion = saved_raw
            .and_then(|raw| raw.get("bed_exclude_area"))
            .map_or_else(Vec::new, point_pairs);
        Some(SavedCliBed {
            size: [width, depth, height],
            exclusion,
        })
    }
}

impl SavedCliBed {
    pub(crate) fn recenter(
        self,
        mut project: Project,
        plate: Option<u32>,
        enable_timelapse: bool,
    ) -> Result<Project, SliceError> {
        let (width, depth) = crate::project::plate_dimensions(project.settings());
        let dimensions = [
            width,
            depth,
            project.settings().printer.remaining.printable_height.0 as i32,
        ];
        let printer = &project.settings().printer.remaining;
        let mut old = self.size;
        for (saved, current) in old.iter_mut().zip(dimensions) {
            if *saved == 0 {
                *saved = current;
            }
        }
        if old.into_iter().any(|extent| extent <= 0) {
            return Ok(project);
        }
        let exclusion = &printer.bed_exclude_area.0;
        let same_exclusion = exclusion.iter().map(|p| (p.x, p.y)).eq(self.exclusion);
        if old != dimensions {
            let exclude = exclusion_span_or_zero(exclusion);
            return recenter_changed_bed(
                project,
                old,
                ChangedBed {
                    new: dimensions,
                    exclusion: exclude,
                },
                enable_timelapse,
                plate,
            );
        }
        if exclusion.is_empty() || same_exclusion {
            return Ok(project);
        }
        let exclude = exclusion_span_or_zero(exclusion);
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
        recenter_shrunk_bed(project, dimensions, bed, exclude, enable_timelapse)
    }
}

fn point_pairs(value: &RawConfigValue) -> Vec<(f64, f64)> {
    let tokens: Vec<String> = match value {
        RawConfigValue::List(items) => items
            .iter()
            .filter_map(|item| match item {
                RawConfigValue::Text(token) => Some(token.clone()),
                RawConfigValue::Number(number) => Some(number.to_string()),
                _ => None,
            })
            .collect(),
        RawConfigValue::Text(token) => token.split(';').map(str::to_owned).collect(),
        _ => return Vec::new(),
    };
    tokens
        .iter()
        .filter_map(|token| {
            let (x, y) = token.split_once('x')?;
            Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
        })
        .collect()
}
