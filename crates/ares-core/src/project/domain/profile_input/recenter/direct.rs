//! Direct CLI placement after the saved presets and overrides have been merged.

use super::Project;
use crate::Point2d;
use crate::project::plate_dimensions;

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
        let (width, depth) = if saved("printable_area") {
            if printer.printable_area.0.len() >= 4 {
                plate_dimensions(settings)
            } else {
                (0, 0)
            }
        } else {
            let (width, depth) = super::super::default_printable_area_size();
            (width as i32, depth as i32)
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

impl Project {
    /// OrcaSlicer.cpp:1370,1911–1916 captures only present options, before preset and CLI overrides.
    pub(crate) fn saved_clearance(&self) -> [f32; 3] {
        let raw = &self.documents().project_settings_raw;
        self.clearances().map(|(key, value)| {
            if raw.contains_key(key) {
                value as f32
            } else {
                0.0
            }
        })
    }

    /// OrcaSlicer.cpp:5331–5333 compares the saved floats with the doubles in use.
    pub(crate) fn clearance_differs(&self, saved: [f32; 3]) -> bool {
        saved
            .into_iter()
            .zip(self.clearances())
            .any(|(old, (_, now))| old != 0.0 && f64::from(old) != now)
    }

    fn clearances(&self) -> [(&'static str, f64); 3] {
        let printer = &self.settings().printer.remaining;
        [
            (
                "extruder_clearance_height_to_rod",
                printer.extruder_clearance_height_to_rod.0,
            ),
            (
                "extruder_clearance_height_to_lid",
                printer.extruder_clearance_height_to_lid.0,
            ),
            (
                "extruder_clearance_radius",
                printer.extruder_clearance_radius.0,
            ),
        ]
    }
}

impl SavedBed {
    /// OrcaSlicer.cpp:4372–4382,4414–4443,5329–5341. The same decision
    /// suppresses automatic arrangement for changed sequential clearances.
    pub(crate) fn changed(self, project: &Project) -> bool {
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
            return false;
        }
        let exclusion = &printer.bed_exclude_area.0;
        old.into_iter().zip(new).any(|(a, b)| a > b)
            || old[0] < width
            || old[1] < depth
            || (!exclusion.is_empty() && *exclusion != self.exclusion)
    }
}
