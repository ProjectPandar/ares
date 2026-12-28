//! Pre-1.5.9 3MF plate-grid translation (`OrcaSlicer.cpp:1780-1784, 4447-4456, 4602-4620`,
//! `PartPlate.hpp:907`).

use super::super::super::plate_selection::{compute_colum_count, plate_origin_at};
use super::super::Project;
use super::translate_saved_plates;
use crate::{SliceError, plater::cli_shrink_tower_bounds};

/// `bed3d_ax3s_default_tip_radius` (1.25f) truncated to `int` by
/// `PartPlateList::reset_size(int, int, ...)` (`PartPlate.hpp:907`).
const OLD_GRID_EXTRA_MM: i32 = 1;

pub(super) struct PreTranslatedBounds {
    pub(super) objects: Vec<Option<([f64; 3], [f64; 3])>>,
    pub(super) towers: Vec<Option<([f64; 3], [f64; 3])>>,
}

impl Project {
    /// `OrcaSlicer.cpp:1780-1788`: `(file_version < Semver(1, 5, 9)) && !config.empty()`.
    /// Evaluated against the raw embedded config before CLI defaults are seeded; an
    /// unparsed or missing version stays at `Semver::zero()` (`0.0.0 < 1.5.9`).
    pub(crate) fn is_pre_1_5_9_project(&self) -> bool {
        let docs = self.documents();
        if !docs.bbl_family_3mf || !self.embedded_config_nonempty {
            return false;
        }
        match docs.preset_file_version.as_deref() {
            Some(version) => crate::project::preset_version::older_than(version, (1, 5, 9)),
            None => true,
        }
    }
}

/// Reloads plate membership on the pre-1.5.9 `(old_w + 1, old_d + 1)` grid,
/// optionally captures `check_plate_wipe_tower` bounds for `shrink_to_new_bed == 2`
/// before translation (`OrcaSlicer.cpp:4701-4711`), translates plates `1..N` onto
/// the normal `(old_w, old_d)` origins, and reloads membership on the normal grid.
pub(super) fn apply_if_needed(
    mut project: Project,
    translate_old: bool,
    (old, dimensions): ([i32; 3], [i32; 3]),
    (plate, exclusion_changed, enable_timelapse): (Option<u32>, bool, bool),
    preparation: Option<(
        &crate::options::flush_matrix::PreparationContext,
        &crate::ConfigOverrides,
    )>,
) -> Result<(Project, Option<PreTranslatedBounds>), SliceError> {
    if !translate_old {
        return Ok((project, None));
    }
    project.prepare_import_scope(plate);
    let old_grid = [
        old[0] + OLD_GRID_EXTRA_MM,
        old[1] + OLD_GRID_EXTRA_MM,
        old[2],
    ];
    let mut project = crate::plater::reload_plate_membership_with_grid(
        project,
        (old_grid[0], old_grid[1]),
        old_grid[2],
    );
    let needs_shrink_2 =
        (old[0] > dimensions[0] || old[1] > dimensions[1] || old[2] > dimensions[2])
            || (old == dimensions && exclusion_changed && project.plates.len() > 1);
    let pre_bounds = if needs_shrink_2 {
        let objects: Vec<_> = project
            .plates
            .iter()
            .map(|plate| project.imported_plate_bbox(plate, None))
            .collect();
        let (next, towers) =
            cli_shrink_tower_bounds(project, old_grid, &objects, enable_timelapse, preparation)?;
        project = next;
        Some(PreTranslatedBounds { objects, towers })
    } else {
        None
    };
    let count = project.plates.len();
    if count > 1 {
        let cols = compute_colum_count(count);
        let shifts = (0..count).map(|index| {
            if index == 0 {
                [0.0, 0.0]
            } else {
                let (old_x, old_y) = plate_origin_at(index, cols, (old_grid[0], old_grid[1]));
                let (new_x, new_y) = plate_origin_at(index, cols, (old[0], old[1]));
                [new_x - old_x, new_y - old_y]
            }
        });
        translate_saved_plates(&mut project, shifts);
    }
    let project =
        crate::plater::reload_plate_membership_with_grid(project, (old[0], old[1]), old[2]);
    Ok((project, pre_bounds))
}
