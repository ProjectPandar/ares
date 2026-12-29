use crate::{Nullable, OrcaFloat, Point2d, ProjectSettings, SliceError};

#[derive(Clone, Debug, PartialEq)]
pub struct DownwardMachine {
    pub name: String,
    pub printable_width: i32,
    pub printable_depth: i32,
    pub printable_height: i32,
    pub exclude_width: i32,
    pub exclude_depth: i32,
    pub wrapping_width: i32,
    pub wrapping_depth: i32,
}

pub enum DownwardMachineLoad {
    Machine(DownwardMachine),
    InvalidTypeOrFrom,
}

/// Resolves one downward machine preset through the CLI preset loader and
/// builds its printable shape (`OrcaSlicer.cpp:4736-4800`). Core stays free of
/// filesystem access: the CLI only reads the preset files and sources.
pub fn load_downward_machine(
    file: &crate::LoadSettingsFile<'_>,
    sources: Option<&crate::LoadedPresetSources>,
) -> Result<DownwardMachineLoad, SliceError> {
    let resolved = crate::profiles::resolve_cli_preset(file, sources)?;
    if resolved.kind != "machine" || resolved.from != "system" {
        return Ok(DownwardMachineLoad::InvalidTypeOrFrom);
    }
    let settings = resolved.settings.ok_or_else(|| {
        SliceError::InvalidInput("resolved downward machine preset has no settings".to_owned())
    })?;
    Ok(DownwardMachineLoad::Machine(
        DownwardMachine::from_settings(&resolved.name, &settings, resolved.has_printable_height),
    ))
}

impl DownwardMachine {
    fn from_settings(name: &str, settings: &ProjectSettings, has_printable_height: bool) -> Self {
        let printer = &settings.printer;
        let mut machine = Self {
            name: name.to_owned(),
            printable_width: 0,
            printable_depth: 0,
            printable_height: 0,
            exclude_width: 0,
            exclude_depth: 0,
            wrapping_width: 0,
            wrapping_depth: 0,
        };
        let printable_height = if has_printable_height {
            printer.remaining.printable_height.0 as i32
        } else {
            0
        };
        let area = &printer.remaining.printable_area.0;
        if area.len() >= 4
            && let Some((min, max)) = point_box(area)
        {
            machine.printable_width = (max[0] - min[0]) as i32;
            machine.printable_depth = (max[1] - min[1]) as i32;
            machine.printable_height = printable_height;
        }
        if let Some((min, max)) = rect(printer.remaining.bed_exclude_area.0.as_slice()) {
            machine.exclude_width = (max[0] - min[0]) as i32;
            machine.exclude_depth = (max[1] - min[1]) as i32;
        }
        if let Some((min, max)) = rect(printer.gcode.wrapping_exclude_area.0.as_slice()) {
            machine.wrapping_width = (max[0] - min[0]) as i32;
            machine.wrapping_depth = (max[1] - min[1]) as i32;
        }
        apply_extruder_limits(
            &mut machine,
            &printer.remaining.extruder_printable_area.0,
            &printer.remaining.extruder_printable_height.0,
        );
        machine
    }
}

fn apply_extruder_limits(
    machine: &mut DownwardMachine,
    areas: &[Vec<Point2d>],
    heights: &[Nullable<OrcaFloat>],
) {
    if areas.is_empty() || heights.len() != areas.len() {
        return;
    }
    let mut min = [0_i32, 0];
    let mut max = [machine.printable_width, machine.printable_depth];
    let mut height = f64::from(machine.printable_height);
    for (area, height_value) in areas.iter().zip(heights) {
        let (area_min, area_max) = rounded_box(area).unwrap_or(([0, 0], [0, 0]));
        min[0] = min[0].max(area_min[0]);
        min[1] = min[1].max(area_min[1]);
        max[0] = max[0].min(area_max[0]);
        max[1] = max[1].min(area_max[1]);
        if let Nullable::Value(value) = height_value {
            height = height.min(value.0);
        }
    }
    machine.printable_width = max[0] - min[0];
    machine.printable_depth = max[1] - min[1];
    machine.printable_height = height as i32;
}

fn point_box(points: &[Point2d]) -> Option<([f64; 2], [f64; 2])> {
    let first = points.first()?;
    let mut min = [first.x, first.y];
    let mut max = min;
    for point in &points[1..] {
        min[0] = min[0].min(point.x);
        min[1] = min[1].min(point.y);
        max[0] = max[0].max(point.x);
        max[1] = max[1].max(point.y);
    }
    Some((min, max))
}

/// `BoundingBox::merge({x, y})` builds an integer `Point` with
/// `std::round` on each coordinate (`Point.hpp`, `BoundingBox.hpp`).
fn rounded_box(points: &[Point2d]) -> Option<([i32; 2], [i32; 2])> {
    let first = points.first()?;
    let rounded = |point: Point2d| [point.x.round() as i32, point.y.round() as i32];
    let mut min = rounded(*first);
    let mut max = min;
    for point in &points[1..] {
        let [x, y] = rounded(*point);
        min[0] = min[0].min(x);
        min[1] = min[1].min(y);
        max[0] = max[0].max(x);
        max[1] = max[1].max(y);
    }
    Some((min, max))
}

fn rect(points: &[Point2d]) -> Option<([f64; 2], [f64; 2])> {
    if points.len() < 4 {
        return None;
    }
    let first = points[0];
    let third = points[2];
    Some(([first.x, first.y], [third.x, third.y]))
}

pub fn compatible_downward_machines(
    object_size: [f64; 3],
    machines: &[DownwardMachine],
    wrapping_enabled: bool,
) -> Vec<String> {
    machines
        .iter()
        .filter(|machine| fits(object_size, machine, wrapping_enabled))
        .map(|machine| machine.name.clone())
        .collect()
}

pub(crate) type ProjectCheck<'a> = (&'a [DownwardMachine], &'a mut Vec<String>);

pub(crate) fn check_project(
    project: &crate::Project,
    selection: Option<u32>,
    check: Option<ProjectCheck<'_>>,
) {
    let Some((machines, report)) = check else {
        return;
    };
    let sizes = plate_sizes(project, selection);
    let wrapping_enabled = project.settings().process.gcode.enable_wrapping_detection.0;
    report.extend(
        machines
            .iter()
            .filter(|machine| {
                sizes
                    .iter()
                    .all(|&size| fits(size, machine, wrapping_enabled))
            })
            .map(|machine| machine.name.clone()),
    );
}

/// `plate_obj_size_infos[index].obj_bbox.size()` (`OrcaSlicer.cpp:4414-4713`,
/// `:4823-4894`): every saved plate contributes; a printable wipe tower is
/// merged with its brim into the plate bounding box before sizing.
fn plate_sizes(project: &crate::Project, selection: Option<u32>) -> Vec<[f64; 3]> {
    let selected = selection.and_then(|id| project.plates().iter().find(|plate| plate.id() == id));
    let object_bounds: Vec<_> = project
        .plates()
        .iter()
        .map(|plate| project.imported_plate_bbox(plate, selected))
        .collect();
    let shape = crate::project::plate_bounds::shape(project.settings());
    let (width, depth) = crate::project::plate_bounds::dimensions(shape);
    let height = project.settings().printer.remaining.printable_height.0 as i32;
    let bounds = match crate::plater::cli_shrink_tower_bounds(
        project.copy_for_slice(),
        ([width, depth, height], shape),
        &object_bounds,
        false,
    ) {
        Ok((_, towers)) => object_bounds
            .into_iter()
            .zip(towers)
            .map(|(objects, tower)| tower.or(objects))
            .collect::<Vec<_>>(),
        Err(_) => object_bounds,
    };
    bounds
        .into_iter()
        .map(|bounds| {
            bounds.map_or([0.0; 3], |(min, max)| {
                [max[0] - min[0], max[1] - min[1], max[2] - min[2]]
            })
        })
        .collect()
}

fn fits(size: [f64; 3], machine: &DownwardMachine, wrapping_enabled: bool) -> bool {
    if size[2] > f64::from(machine.printable_height)
        || size[1] > f64::from(machine.printable_depth)
        || size[0] > f64::from(machine.printable_width)
    {
        return false;
    }
    if machine.exclude_width > 0 {
        let real_width = machine.printable_width - machine.exclude_width;
        let real_depth = machine.printable_depth - machine.exclude_depth;
        if size[0] > f64::from(real_width) && size[1] > f64::from(real_depth) {
            return false;
        }
    }
    !wrapping_enabled
        || machine.wrapping_width <= 0
        || size[1] <= f64::from(machine.printable_depth - machine.wrapping_depth)
}
