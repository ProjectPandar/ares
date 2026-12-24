//! Retained CLI bed placement (`OrcaSlicer.cpp:4426–4436,4539–4713`).

mod direct;
mod saved_plates;
mod shared;
use saved_plates::translate_saved_plates;

use shared::SharedCenter;

use super::super::plate_selection::{compute_colum_count, plate_origin_at};
use super::{
    Project, bed_center_offset, larger_bed_offset, point_pairs, saved_bed_size, shift_wipe_tower,
};
use crate::project::{effective_config::usage::has_wipe_tower, raw_settings::RawConfigValue};
use crate::{
    Point2d, SliceError,
    plater::{cli_recenter_bounds, cli_shrink_tower_bounds},
};

pub(crate) struct SavedCliBed {
    size: [i32; 3],
    exclusion: Vec<(f64, f64)>,
    rectangle_at_origin: bool,
    belt_printer: bool,
}

impl Project {
    pub(crate) fn capture_cli_refresh_bed(&self) -> Option<SavedCliBed> {
        if !self.documents.bbl_family_3mf {
            return None;
        }
        let raw = &self.documents.project_settings_raw;
        let size = saved_bed_size(raw).map(|extent| extent as i32);
        let exclusion = raw
            .get("bed_exclude_area")
            .map_or_else(Vec::new, point_pairs);
        let printer = &self.settings().printer.remaining;
        let area = &printer.printable_area.0;
        let rectangle_at_origin =
            rectangle_span(area).is_some() && (area[0].x, area[0].y) == (0.0, 0.0);
        Some(SavedCliBed {
            size,
            exclusion,
            rectangle_at_origin,
            belt_printer: printer.belt_printer.0,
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
        if project.cli_plate_data_src_present {
            project.prepare_import_scope(plate);
            project = reload_on_saved_bed(project, self.size);
        }
        let printer = &project.settings().printer.remaining;
        let area = &printer.printable_area.0;
        let Some([width, depth]) = rectangle_span(area) else {
            return Ok(project);
        };
        let dimensions = [
            width as i32,
            depth as i32,
            printer.printable_height.0 as i32,
        ];
        let old = saved_or_current(self.size, dimensions);
        if old.into_iter().any(|extent| extent <= 0) {
            return Ok(project);
        }
        let exclusion = &printer.bed_exclude_area.0;
        let same_exclusion = exclusion.iter().map(|p| (p.x, p.y)).eq(self.exclusion);
        let frame_compatible = self.rectangle_at_origin
            && (area[0].x, area[0].y) == (0.0, 0.0)
            && self.belt_printer == printer.belt_printer.0;
        if old != dimensions {
            let exclude = exclusion_span_or_zero(exclusion);
            return recenter_changed_bed(
                project,
                old,
                ChangedBed {
                    new: dimensions,
                    exclusion: exclude,
                    frame_compatible,
                },
                enable_timelapse,
            );
        }
        if exclusion.is_empty() || same_exclusion {
            return Ok(project);
        }
        let exclude = exclusion_span_or_zero(exclusion);
        let bed = [dimensions[0], dimensions[1]];
        if project.plates.len() == 1 {
            let (mut project, bounds) = cli_recenter_bounds(project)?;
            if let Some(bounds) = bounds {
                let shared = SharedCenter::from_project(&project, bed);
                let center = exclusion_center(bed, exclude, bounds, &shared);
                translate_plate(&mut project, bed_center_offset(center, bounds));
            }
            return Ok(project);
        }
        let print = &project.settings().process.print;
        if self.rectangle_at_origin
            && !self.belt_printer
            && !printer.belt_printer.0
            && (area[0].x, area[0].y) == (0.0, 0.0)
            && print.timelapse_type != crate::ProcessTimelapseType::Smooth
            && !has_wipe_tower(project.settings(), project.cli_filament_count())
            && let Some(plate) = plate.filter(|id| project.plates.iter().any(|p| p.id() == *id))
        {
            project.prepare_import_scope(Some(plate));
            recenter_selected_exclusion(&mut project, bed, exclude);
        }
        Ok(project)
    }
}

/// `OrcaSlicer.cpp:4377-4382`: an extent missing from the saved project is the current one.
fn saved_or_current(saved: [i32; 3], current: [i32; 3]) -> [i32; 3] {
    std::array::from_fn(|axis| match saved[axis] {
        0 => current[axis],
        extent => extent,
    })
}

/// `OrcaSlicer.cpp:4453,4701`: `load_from_3mf_structure` rebuilds the plate membership on the
/// grid of the saved bed, before `translate_models`.
pub(crate) fn reload_on_saved_bed(project: Project, saved: [i32; 3]) -> Project {
    let (width, depth) = crate::project::plate_dimensions(project.settings());
    let height = project.settings().printer.remaining.printable_height.0 as i32;
    let [width, depth, height] = saved_or_current(saved, [width, depth, height]);
    crate::plater::reload_plate_membership_with_grid(project, (width, depth), height)
}

struct ChangedBed {
    new: [i32; 3],
    exclusion: [f64; 2],
    frame_compatible: bool,
}

fn recenter_changed_bed(
    mut project: Project,
    old: [i32; 3],
    change: ChangedBed,
    enable_timelapse: bool,
) -> Result<Project, SliceError> {
    let ChangedBed {
        new,
        exclusion,
        frame_compatible,
    } = change;
    let [old_width, old_depth, old_height] = old;
    let [width, depth, height] = new;
    if old_width > width || old_depth > depth || old_height > height {
        project.pending_bed_reduction = Some((old, new));
        if !frame_compatible {
            return Ok(project);
        }
        return recenter_shrunk_bed(project, old, [width, depth], exclusion, enable_timelapse);
    }
    if (old_width < width || old_depth < depth) && frame_compatible {
        translate_to_larger_bed(&mut project, [old_width, old_depth], [width, depth]);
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
    old: [i32; 3],
    bed: [i32; 2],
    exclusion: [f64; 2],
    enable_timelapse: bool,
) -> Result<Project, SliceError> {
    let object_bounds: Vec<_> = project
        .plates
        .iter()
        .map(|plate| project.imported_plate_bbox(plate, None))
        .collect();
    let shared = SharedCenter::from_project(&project, bed);
    let (mut project, tower_bounds) =
        cli_shrink_tower_bounds(project, old, &object_bounds, enable_timelapse)?;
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
    Ok(crate::plater::reload_plate_membership_with_grid(
        project,
        (bed[0], bed[1]),
        height,
    ))
}

fn recenter_selected_exclusion(project: &mut Project, bed: [i32; 2], exclusion: [f64; 2]) {
    let shared = SharedCenter::from_project(project, bed);
    let cols = compute_colum_count(project.plates.len());
    // Equal-size beds keep their grid, so the local anchor shift is also the world shift.
    let offsets: Vec<_> = project
        .plates
        .iter()
        .enumerate()
        .map(|(index, plate)| {
            // The selected import can leave original plate slots without loaded geometry.
            let bounds = project.imported_plate_bbox(plate, None).unwrap_or_default();
            let (x, y) = plate_origin_at(index, cols, (bed[0], bed[1]));
            let [center_x, center_y] = exclusion_center(bed, exclusion, bounds, &shared);
            bed_center_offset([x + center_x, y + center_y], bounds)
        })
        .collect();
    translate_saved_plates(project, offsets.iter().copied());
    shift_stored_plate_anchors(project, offsets.iter().copied(), false);
}

fn translate_to_larger_bed(project: &mut Project, old: [i32; 2], new: [i32; 2]) {
    let center = larger_bed_offset(old, new);
    let count = project.plates.len();
    let cols = compute_colum_count(count);
    // `translate_models`: the world shift includes the change in grid origin.
    let offsets = (0..count).map(|index| {
        let (old_x, old_y) = plate_origin_at(index, cols, (old[0], old[1]));
        let (new_x, new_y) = plate_origin_at(index, cols, (new[0], new[1]));
        [new_x - old_x + center[0], new_y - old_y + center[1]]
    });
    translate_saved_plates(project, offsets);
    shift_stored_plate_anchors(project, std::iter::repeat_n(center, count), true);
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

/// `translate_models` takes the exclusion span from the first and diagonal corners.
fn rectangle_span(points: &[Point2d]) -> Option<[f64; 2]> {
    let [first, side, diagonal, far_side] = points else {
        return None;
    };
    let corners = [(side.x, side.y), (far_side.x, far_side.y)];
    let expected = [(diagonal.x, first.y), (first.x, diagonal.y)];
    let span = [diagonal.x - first.x, diagonal.y - first.y];
    (span.iter().all(|extent| *extent > 0.0)
        && (corners == expected || corners == [expected[1], expected[0]]))
    .then_some(span)
}
