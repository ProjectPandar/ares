//! Direct CLI placement after the saved presets and overrides have been merged.

use super::{Project, exclusion_span_or_zero, recenter_shrunk_bed, translate_to_larger_bed};
use crate::project::{CliPlatePlacement, plate_dimensions};
use crate::{Point2d, SliceError, slicer_context::CliLoadPlacement};

pub(crate) struct SavedBed {
    size: [i32; 3],
    exclusion: Vec<Point2d>,
}

impl crate::project::LoadedProfileProject {
    // OrcaSlicer.cpp:1899–1909 creates a missing area with its default, but
    // reads the height and exclusion only if present in the saved config.
    pub(crate) fn capture_cli_bed(&self) -> SavedBed {
        let saved = |key| self.embedded_raw().is_some_and(|raw| raw.contains_key(key));
        let settings = self.project().settings();
        let printer = &settings.printer.remaining;
        let (width, depth) = if printer.printable_area.0.len() >= 4 {
            plate_dimensions(settings)
        } else {
            (0, 0)
        };
        let height = if saved("printable_height") {
            printer.printable_height.0 as i32
        } else {
            0
        };
        let exclusion = if saved("bed_exclude_area") {
            printer.bed_exclude_area.0.clone()
        } else {
            Vec::new()
        };
        SavedBed {
            size: [width, depth, height],
            exclusion,
        }
    }
}

enum Change {
    Reduced,
    Larger,
    Exclusion,
}

pub(crate) struct BedChange {
    old: [i32; 3],
    new: [i32; 3],
    kind: Change,
}

impl SavedBed {
    /// OrcaSlicer.cpp:4372–4382,4414–4443,5329–5341. The same decision
    /// suppresses automatic arrangement for changed sequential clearances.
    pub(crate) fn change(self, project: &Project) -> Option<BedChange> {
        let printer = &project.settings().printer.remaining;
        let (width, depth) = plate_dimensions(project.settings());
        let new = [width, depth, printer.printable_height.0 as i32];
        let mut old = self.size;
        for (saved, current) in old.iter_mut().zip(new) {
            if *saved == 0 {
                *saved = current;
            }
        }
        if old.into_iter().any(|extent| extent <= 0) {
            return None;
        }
        let exclusion = &printer.bed_exclude_area.0;
        let kind = if old.into_iter().zip(new).any(|(a, b)| a > b) {
            Change::Reduced
        } else if old[0] < width || old[1] < depth {
            Change::Larger
        } else if !exclusion.is_empty() && *exclusion != self.exclusion {
            Change::Exclusion
        } else {
            return None;
        };
        Some(BedChange { old, new, kind })
    }
}

impl BedChange {
    pub(crate) fn apply(
        self,
        mut project: Project,
        plate: Option<u32>,
        options: CliLoadPlacement<'_>,
    ) -> Result<Project, SliceError> {
        let [width, depth, _] = self.new;
        let bed = [width, depth];
        if matches!(self.kind, Change::Larger) {
            translate_to_larger_bed(&mut project, [self.old[0], self.old[1]], bed);
            project.cli_plate_placement = CliPlatePlacement::Translated;
            return Ok(project);
        }
        if matches!(self.kind, Change::Reduced)
            && let Some(report) = options.bed_reduction
        {
            report(self.old, self.new);
        }
        let printer = &project.settings.printer.remaining;
        // The shared center of multiple extruder areas has a separate fit rule.
        if !printer.extruder_printable_area.0.is_empty() {
            return Ok(project);
        }
        project.cli_plate_placement = CliPlatePlacement::Translated;
        let exclude = exclusion_span_or_zero(&printer.bed_exclude_area.0);
        // bbs_3mf.cpp:2202–2221 limits loaded objects while retaining empty grid slots.
        if project.plates().len() > 1 {
            project.prepare_import_scope(plate);
        }
        recenter_shrunk_bed(project, self.old, bed, exclude, options.enable_timelapse)
    }
}
