//! Retained CLI bed placement (`OrcaSlicer.cpp:4426–4436,4539–4713`).

mod bed;
mod direct;
mod old_grid;
mod saved_plates;
mod shared;

pub(crate) use bed::SavedCliBed;
use saved_plates::translate_saved_plates;

use shared::SharedCenter;

use super::super::plate_selection::{compute_colum_count, plate_origin_at};
use super::{
    Project, bed_center_offset, larger_bed_offset, point_pairs, saved_bed_size, shift_wipe_tower,
};
use crate::project::{CliPlatePlacement, raw_settings::RawConfigValue};
use crate::{Point2d, SliceError, plater::cli_shrink_tower_bounds};

struct ChangedBed {
    new: [i32; 3],
    exclusion: [f64; 2],
    has_plates: bool,
    pre_bounds: Option<old_grid::PreTranslatedBounds>,
}

fn recenter_changed_bed(
    mut project: Project,
    old_bed: ([i32; 3], crate::project::plate_bounds::Shape),
    change: ChangedBed,
    enable_timelapse: bool,
    plate: Option<u32>,
) -> Result<Project, SliceError> {
    let (old, old_shape) = old_bed;
    project.cli_plate_placement = CliPlatePlacement::Translated;
    let ChangedBed {
        new,
        exclusion,
        has_plates,
        pre_bounds,
    } = change;
    let [old_width, old_depth, old_height] = old;
    let [width, depth, height] = new;
    if old_width > width || old_depth > depth || old_height > height {
        project.pending_bed_reduction = Some((old, new));
        if !has_plates {
            return Ok(project);
        }
        project.prepare_import_scope(plate);
        return recenter_shrunk_bed(
            project,
            old_bed,
            [width, depth],
            exclusion,
            (enable_timelapse, pre_bounds),
        );
    }
    if has_plates && (old_width < width || old_depth < depth) {
        project = translate_to_larger_bed(project, old, new, old_shape);
    }
    Ok(project)
}

fn exclusion_center(
    bed: [i32; 2],
    exclusion: [f64; 2],
    (min, max): ([f64; 3], [f64; 3]),
    shared: &SharedCenter,
) -> [f64; 2] {
    std::array::from_fn(|axis| {
        if let Some(center) = shared.axis(axis) {
            return center;
        }
        let extent = f64::from(bed[axis]);
        if exclusion[axis] > 0.0 && max[axis] - min[axis] > extent - exclusion[axis] {
            extent / 2.0
        } else {
            (extent + exclusion[axis]) / 2.0
        }
    })
}

fn recenter_shrunk_bed(
    project: Project,
    old_bed: ([i32; 3], crate::project::plate_bounds::Shape),
    bed: [i32; 2],
    exclusion: [f64; 2],
    (enable_timelapse, pre_bounds): (bool, Option<old_grid::PreTranslatedBounds>),
) -> Result<Project, SliceError> {
    let (old, old_shape) = old_bed;
    // `PartPlateList::load_from_3mf_structure` reloads membership under the
    // refreshed shape before `check_plate_wipe_tower` and `translate_models`.
    // When `translate_old` ran, `check_plate_wipe_tower` measured `obj_bbox`
    // before translation and `translate_old` already reloaded normal-grid membership.
    let (mut project, object_bounds, tower_bounds) = match pre_bounds {
        Some(bounds) => (project, bounds.objects, bounds.towers),
        None => {
            let project = crate::plater::reload_plate_membership_with_grid(
                project,
                (old[0], old[1]),
                old[2],
                old_shape,
            );
            let object_bounds: Vec<_> = project
                .plates
                .iter()
                .map(|plate| project.imported_plate_bbox(plate, None))
                .collect();
            let (project, tower_bounds) =
                cli_shrink_tower_bounds(project, old_bed, &object_bounds, enable_timelapse)?;
            (project, object_bounds, tower_bounds)
        }
    };
    let shared = SharedCenter::from_project(&project, bed);
    let cols = compute_colum_count(project.plates.len());
    let shifts: Vec<_> = tower_bounds
        .into_iter()
        .zip(object_bounds)
        .enumerate()
        .map(|(index, (tower, objects))| {
            let bounds = tower.or(objects).unwrap_or_default();
            let (old_x, old_y) = plate_origin_at(index, cols, (old[0], old[1]));
            let (new_x, new_y) = plate_origin_at(index, cols, (bed[0], bed[1]));
            let [x, y] = exclusion_center(bed, exclusion, bounds, &shared);
            let offset = bed_center_offset([new_x + x, new_y + y], bounds);
            // The tower anchor is plate-local; the instances are in the world grid.
            let anchor = [offset[0] + old_x - new_x, offset[1] + old_y - new_y];
            (offset, anchor)
        })
        .collect();
    translate_saved_plates(&mut project, shifts.iter().map(|(world, _)| *world));
    shift_stored_plate_anchors(
        &mut project,
        shifts.into_iter().map(|(_, anchor)| anchor),
        true,
    );
    // Native resets to the current grid and reloads membership again.
    let height = project.settings().printer.remaining.printable_height.0 as i32;
    let shape = crate::project::plate_bounds::shape(project.settings());
    Ok(crate::plater::reload_plate_membership_with_grid(
        project,
        (bed[0], bed[1]),
        height,
        shape,
    ))
}

fn translate_to_larger_bed(
    project: Project,
    old: [i32; 3],
    new: [i32; 3],
    old_shape: crate::project::plate_bounds::Shape,
) -> Project {
    let center = larger_bed_offset([old[0], old[1]], [new[0], new[1]]);
    // `OrcaSlicer.cpp:4753-4759`: the saved bed decides which objects a plate moves.
    let mut project = crate::plater::reload_plate_membership_with_grid(
        project,
        (old[0], old[1]),
        old[2],
        old_shape,
    );
    let count = project.plates.len();
    if count == 1 {
        translate_plate(&mut project, center);
    } else {
        let cols = compute_colum_count(count);
        // `translate_models`: the world shift includes the change in grid origin.
        let offsets = (0..count).map(|index| {
            let (old_x, old_y) = plate_origin_at(index, cols, (old[0], old[1]));
            let (new_x, new_y) = plate_origin_at(index, cols, (new[0], new[1]));
            [new_x - old_x + center[0], new_y - old_y + center[1]]
        });
        translate_saved_plates(&mut project, offsets);
        shift_stored_plate_anchors(&mut project, std::iter::repeat_n(center, count), true);
    }
    let shape = crate::project::plate_bounds::shape(project.settings());
    crate::plater::reload_plate_membership_with_grid(project, (new[0], new[1]), new[2], shape)
}

fn shift_stored_plate_anchors(
    project: &mut Project,
    offsets: impl Iterator<Item = [f64; 2]>,
    extend: bool,
) {
    let raw = &mut project.documents.project_settings_raw;
    let print = &mut project.settings.project.print;
    for (key, positions) in [
        ("wipe_tower_x", &mut print.wipe_tower_x.0),
        ("wipe_tower_y", &mut print.wipe_tower_y.0),
    ] {
        if !raw.contains_key(key) {
            if positions.is_empty() {
                continue;
            }
            let initial = positions
                .iter()
                .map(|position| position.0.to_string())
                .collect::<Vec<_>>();
            raw.insert_strings(key, &initial);
        }
    }
    for (index, offset) in offsets.enumerate() {
        let needs_slot = {
            let raw = &project.documents.project_settings_raw;
            let print = &project.settings.project.print;
            let raw_len = |key: &str| match raw.get(key) {
                Some(RawConfigValue::List(entries)) => Some(entries.len()),
                _ => None,
            };
            index >= print.wipe_tower_x.0.len()
                || index >= print.wipe_tower_y.0.len()
                || raw_len("wipe_tower_x").is_some_and(|len| index >= len)
                || raw_len("wipe_tower_y").is_some_and(|len| index >= len)
        };
        if needs_slot {
            let raw = &project.documents.project_settings_raw;
            let print = &project.settings.project.print;
            let empty_raw = ["wipe_tower_x", "wipe_tower_y"].into_iter().any(|key| {
                matches!(raw.get(key), Some(RawConfigValue::List(entries)) if entries.is_empty())
            });
            if !extend
                || print.wipe_tower_x.0.is_empty()
                || print.wipe_tower_y.0.is_empty()
                || empty_raw
            {
                break;
            }
            crate::project::pad_wipe_tower_positions(project, index + 1);
        }
        let raw = &mut project.documents.project_settings_raw;
        let print = &mut project.settings.project.print;
        for (axis, (key, positions)) in [
            ("wipe_tower_x", &mut print.wipe_tower_x.0),
            ("wipe_tower_y", &mut print.wipe_tower_y.0),
        ]
        .into_iter()
        .enumerate()
        {
            positions[index].0 += offset[axis];
            if let Some(RawConfigValue::List(entries)) = raw.get_mut(key)
                && index < entries.len()
            {
                entries[index] = RawConfigValue::Text(positions[index].0.to_string());
            }
        }
    }
}

fn translate_plate(project: &mut Project, offset: [f64; 2]) {
    translate_saved_plates(project, std::iter::once(offset));
    let print = &mut project.settings.project.print;
    let defaults = [
        print.wipe_tower_x.0.first().map_or(0.0, |value| value.0),
        print.wipe_tower_y.0.first().map_or(0.0, |value| value.0),
    ];
    let raw = &mut project.documents.project_settings_raw;
    shift_wipe_tower(raw, offset, defaults);
    for (key, positions, delta) in [
        ("wipe_tower_x", &mut print.wipe_tower_x.0, offset[0]),
        ("wipe_tower_y", &mut print.wipe_tower_y.0, offset[1]),
    ] {
        if let Some(position) = positions.first_mut() {
            position.0 += delta;
            if !raw.contains_key(key) {
                raw.insert_strings(key, &[position.0.to_string()]);
            }
        }
    }
    crate::project::pad_wipe_tower_positions(project, 1);
}

/// `translate_models` defaults exclusion width/depth to zero until four points exist.
fn exclusion_span_or_zero(points: &[Point2d]) -> [f64; 2] {
    match points {
        [first, _, diagonal, _, ..] => [diagonal.x - first.x, diagonal.y - first.y],
        _ => [0.0; 2],
    }
}
