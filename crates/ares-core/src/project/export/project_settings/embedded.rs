use crate::options::{format_number, json_deserialize::decode};
use crate::project::raw_settings::RawConfigValue;
use crate::{OptionValueKind, ProjectSettings, SliceError};

use super::super::deferred;
use super::{complete_preset_groups, write_raw};

pub(in crate::project::export) fn write_embedded(
    mut raw: crate::project::raw_settings::ProjectSettingsRaw,
    bbl_family: bool,
    overrides: &crate::ConfigOverrides,
    objects: &mut [super::super::geometry::Object],
) -> Result<Vec<u8>, SliceError> {
    crate::project::load::normalize_embedded(&mut raw, &mut Vec::new());
    // OrcaSlicer.cpp:1893: the loaded filament count sizes the preset-group
    // columns (`:3204-3205`); an absent setting counts as zero slots.
    let filament_count = raw
        .get("filament_settings_id")
        .map_or(0, |value| match value {
            RawConfigValue::List(values) => values.len(),
            RawConfigValue::Text(wire) => {
                decode(OptionValueKind::Strings, wire).map_or(0, |decoded| decoded.len())
            }
            _ => 0,
        });
    let (mut materialized, typed) = crate::project::load::materialize_embedded(raw, overrides)?;
    if typed.printer.remaining.printer_technology != crate::options::PrinterTechnology::Fff
        || typed.project.print.nozzle_diameter.0.len() > 1
    {
        return Err(deferred("expected a single-nozzle FFF machine"));
    }
    if !materialized.contains_key("flush_volumes_matrix") {
        materialized.insert_strings(
            "flush_volumes_matrix",
            &typed
                .project
                .print
                .flush_volumes_matrix
                .0
                .iter()
                .copied()
                .map(format_number)
                .collect::<Vec<_>>(),
        );
    }
    complete_preset_groups(&mut materialized, filament_count);
    if !materialized.contains_key("print_compatible_printers") {
        materialized.insert_strings(
            "print_compatible_printers",
            &typed.project.preset.print_compatible_printers.0,
        );
    }
    if bbl_family && !materialized.contains_key("upward_compatible_machine") {
        materialized.insert_strings(
            "upward_compatible_machine",
            &typed.printer.remaining.upward_compatible_machine.0,
        );
    }
    if !bbl_family && let [object] = objects {
        // Several objects were already arranged by the project arrange
        // job in the plain loader; one object takes the centered outcome.
        center_object_on_plate(object, &typed);
    }
    write_raw(&materialized, false)
}

fn center_object_on_plate(object: &mut super::super::geometry::Object, typed: &ProjectSettings) {
    // Single-object arrange outcome: footprint centered on the plate
    // (`OrcaSlicer.cpp:5619` arrange block for a non-bbl first file).
    let area = &typed.printer.remaining.printable_area.0;
    let Some(first) = area.first() else { return };
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (first.x, first.x, first.y, first.y);
    for point in area {
        min_x = min_x.min(point.x);
        max_x = max_x.max(point.x);
        min_y = min_y.min(point.y);
        max_y = max_y.max(point.y);
    }
    let (Some(instance), Some(part)) = (object.instances.first_mut(), object.parts.first()) else {
        return;
    };
    if part.mesh.vertices.is_empty() {
        return;
    }
    let matrix = instance.transform.as_matrix();
    let (mut world_min_x, mut world_max_x, mut world_min_y, mut world_max_y) = (
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    );
    for vertex in &part.mesh.vertices {
        let [x, y, z] = vertex.map(f64::from);
        let world_x = matrix[0][0] * x + matrix[0][1] * y + matrix[0][2] * z + matrix[0][3];
        let world_y = matrix[1][0] * x + matrix[1][1] * y + matrix[1][2] * z + matrix[1][3];
        world_min_x = world_min_x.min(world_x);
        world_max_x = world_max_x.max(world_x);
        world_min_y = world_min_y.min(world_y);
        world_max_y = world_max_y.max(world_y);
    }
    let dx = (min_x + max_x) * 0.5 - (world_min_x + world_max_x) * 0.5;
    let dy = (min_y + max_y) * 0.5 - (world_min_y + world_max_y) * 0.5;
    instance.transform = instance
        .transform
        .pretranslated(crate::Point3d::new(dx, dy, 0.0));
}
