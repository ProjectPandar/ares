//! Retained CLI bed placement (`OrcaSlicer.cpp:4426–4436,4539–4713`).

use std::collections::BTreeMap;

use super::super::plate_selection::{compute_colum_count, plate_origin_at};
use super::{
    Project, bed_center_offset, larger_bed_offset, point_pairs, saved_bed_size, shift_wipe_tower,
};
use crate::project::{effective_config::usage::has_wipe_tower, raw_settings::RawConfigValue};
use crate::{Point2d, Point3d, SliceError, plater::cli_recenter_bounds};

pub(crate) struct SavedCliBed {
    size: [i32; 3],
    exclusion: Vec<(f64, f64)>,
    rectangle_at_origin: bool,
}

impl Project {
    pub(crate) fn capture_cli_refresh_bed(&self) -> Option<SavedCliBed> {
        if !self.documents.bbl_family_3mf {
            return None;
        }
        let raw = &self.documents.project_settings_raw;
        let size = saved_bed_size(raw).map(|extent| extent as i32);
        if size.into_iter().any(|extent| extent <= 0) {
            return None;
        }
        let exclusion = raw
            .get("bed_exclude_area")
            .map_or_else(Vec::new, point_pairs);
        let printer = &self.settings().printer.remaining;
        let area = &printer.printable_area.0;
        let rectangle_at_origin = !printer.belt_printer.0
            && printer.extruder_printable_area.0.is_empty()
            && rectangle_span(area).is_some()
            && (area[0].x, area[0].y) == (0.0, 0.0);
        Some(SavedCliBed {
            size,
            exclusion,
            rectangle_at_origin,
        })
    }
}

impl SavedCliBed {
    pub(crate) fn recenter(
        self,
        mut project: Project,
        plate: Option<u32>,
    ) -> Result<(Project, bool), SliceError> {
        let printer = &project.settings().printer.remaining;
        let area = &printer.printable_area.0;
        let Some([width, depth]) = rectangle_span(area) else {
            return Ok((project, false));
        };
        let dimensions = [
            width as i32,
            depth as i32,
            printer.printable_height.0 as i32,
        ];
        if !printer.extruder_printable_area.0.is_empty() {
            return Ok((project, false));
        }
        let exclusion = &printer.bed_exclude_area.0;
        let same_exclusion = exclusion.iter().map(|p| (p.x, p.y)).eq(self.exclusion);
        if self.size != dimensions {
            let [old_width, old_depth, old_height] = self.size;
            let [width, depth, height] = dimensions;
            if !self.rectangle_at_origin
                || printer.belt_printer.0
                || (area[0].x, area[0].y) != (0.0, 0.0)
                || !same_exclusion
                || height != old_height
                || width < old_width
                || depth < old_depth
            {
                return Ok((project, false));
            }
            translate_to_larger_bed(&mut project, [old_width, old_depth], [width, depth]);
            return Ok((project, true));
        }
        if same_exclusion {
            return Ok((project, false));
        }
        let Some(exclude) = rectangle_span(exclusion) else {
            return Ok((project, false));
        };
        let bed = [dimensions[0], dimensions[1]];
        if project.plates.len() == 1 {
            let (mut project, bounds) = cli_recenter_bounds(project)?;
            if let Some(bounds) = bounds {
                let center = exclusion_center(bed, exclude, bounds);
                translate_plate(&mut project, bed_center_offset(center, bounds));
            }
            return Ok((project, false));
        }
        let print = &project.settings().process.print;
        if self.rectangle_at_origin
            && !printer.belt_printer.0
            && (area[0].x, area[0].y) == (0.0, 0.0)
            && print.timelapse_type != crate::ProcessTimelapseType::Smooth
            && !has_wipe_tower(project.settings(), project.cli_filament_count())
            && let Some(plate) = plate.filter(|id| project.plates.iter().any(|p| p.id() == *id))
        {
            project.prepare_import_scope(Some(plate));
            recenter_selected_exclusion(&mut project, bed, exclude);
        }
        Ok((project, false))
    }
}

fn exclusion_center(
    bed: [i32; 2],
    exclusion: [f64; 2],
    (min, max): ([f64; 3], [f64; 3]),
) -> [f64; 2] {
    std::array::from_fn(|axis| {
        let extent = f64::from(bed[axis]);
        if max[axis] - min[axis] > extent - exclusion[axis] {
            extent / 2.0
        } else {
            (extent + exclusion[axis]) / 2.0
        }
    })
}

fn recenter_selected_exclusion(project: &mut Project, bed: [i32; 2], exclusion: [f64; 2]) {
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
            let [center_x, center_y] = exclusion_center(bed, exclusion, bounds);
            bed_center_offset([x + center_x, y + center_y], bounds)
        })
        .collect();
    translate_saved_plates(project, offsets.iter().copied());
    shift_stored_plate_anchors(project, offsets.iter().copied());
}

fn translate_to_larger_bed(project: &mut Project, old: [i32; 2], new: [i32; 2]) {
    let center = larger_bed_offset(old, new);
    let count = project.plates.len();
    if count == 1 {
        translate_plate(project, center);
        return;
    }
    let cols = compute_colum_count(count);
    // `translate_models`: the world shift includes the change in grid origin.
    let offsets = (0..count).map(|index| {
        let (old_x, old_y) = plate_origin_at(index, cols, (old[0], old[1]));
        let (new_x, new_y) = plate_origin_at(index, cols, (new[0], new[1]));
        [new_x - old_x + center[0], new_y - old_y + center[1]]
    });
    translate_saved_plates(project, offsets);
    shift_stored_plate_anchors(project, std::iter::repeat_n(center, count));
}

fn translate_saved_plates(project: &mut Project, shifts: impl Iterator<Item = [f64; 2]>) {
    let offsets: BTreeMap<_, _> = project
        .plates
        .iter()
        .zip(shifts)
        .flat_map(|(plate, [x, y])| {
            let shift = Point3d::new(x, y, 0.0);
            plate
                .instances()
                .iter()
                .copied()
                .map(move |identity| (identity, shift))
        })
        .collect();
    let instances = project.objects.iter_mut().flat_map(|object| {
        object
            .instances
            .iter_mut()
            .chain(&mut object.import_instances)
    });
    for instance in instances {
        let Some(label) = instance.saved_identify_id() else {
            continue;
        };
        let identity = [instance.object_id(), instance.instance_id(), label];
        if let Some(&shift) = offsets.get(&identity) {
            instance.transform = instance.transform.pretranslated(shift);
        }
    }
}

fn shift_stored_plate_anchors(
    project: &mut Project,
    offsets: impl Iterator<Item = [f64; 2]> + Clone,
) {
    let raw = &mut project.documents.project_settings_raw;
    let print = &mut project.settings.project.print;
    for (axis, (key, positions)) in [
        ("wipe_tower_x", &mut print.wipe_tower_x.0),
        ("wipe_tower_y", &mut print.wipe_tower_y.0),
    ]
    .into_iter()
    .enumerate()
    {
        let Some(RawConfigValue::List(entries)) = raw.get_mut(key) else {
            continue;
        };
        for ((entry, position), offset) in entries.iter_mut().zip(positions).zip(offsets.clone()) {
            position.0 += offset[axis];
            *entry = RawConfigValue::Text(position.0.to_string());
        }
    }
}

fn translate_plate(project: &mut Project, offset: [f64; 2]) {
    project.translate_all_instances(offset);
    let raw = &mut project.documents.project_settings_raw;
    shift_wipe_tower(raw, offset);
    let print = &mut project.settings.project.print;
    for (key, positions, delta) in [
        ("wipe_tower_x", &mut print.wipe_tower_x.0, offset[0]),
        ("wipe_tower_y", &mut print.wipe_tower_y.0, offset[1]),
    ] {
        if raw.contains_key(key)
            && let Some(position) = positions.first_mut()
        {
            position.0 += delta;
        }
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
