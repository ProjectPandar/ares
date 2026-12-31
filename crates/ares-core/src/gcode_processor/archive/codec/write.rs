use std::collections::BTreeMap;

use super::super::{
    FilamentInfo, FilamentNozzles, PlateInstance, SliceInfoVectors, SliceNozzle, SlicedArchive,
    SlicedArchiveObject, WindowSliceSnapshot,
};
use super::invalid;
use crate::gcode_processor::{CustomGCodeItem, CustomGCodeType};
use crate::project::{CliPlatePlacement, ProjectPresetKind};
use crate::{CustomGCodeInfo, CustomGCodeMode, PrintStatistics, ProjectFilamentMapMode};

struct Writer {
    bytes: Vec<u8>,
}

impl Writer {
    fn new() -> Self {
        Self {
            bytes: Vec::with_capacity(1024),
        }
    }

    fn u8(&mut self, value: u8) {
        self.bytes.push(value);
    }

    fn bool(&mut self, value: bool) {
        self.u8(u8::from(value));
    }

    fn u32(&mut self, value: u32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn i32(&mut self, value: i32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn u64(&mut self, value: u64) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn usize(&mut self, value: usize) -> Result<(), crate::SliceError> {
        let value = u64::try_from(value).map_err(|_| invalid("usize exceeds u64"))?;
        self.u64(value);
        Ok(())
    }

    fn f32(&mut self, value: f32) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn f64(&mut self, value: f64) {
        self.bytes.extend_from_slice(&value.to_le_bytes());
    }

    fn len(&mut self, value: usize) -> Result<(), crate::SliceError> {
        let value = u32::try_from(value).map_err(|_| invalid("length exceeds u32"))?;
        self.u32(value);
        Ok(())
    }

    fn str(&mut self, value: &str) -> Result<(), crate::SliceError> {
        self.len(value.len())?;
        self.bytes.extend_from_slice(value.as_bytes());
        Ok(())
    }

    fn bytes(&mut self, value: &[u8]) -> Result<(), crate::SliceError> {
        self.len(value.len())?;
        self.bytes.extend_from_slice(value);
        Ok(())
    }
}

fn write_vec<T>(
    w: &mut Writer,
    values: &[T],
    f: impl Fn(&mut Writer, &T) -> Result<(), crate::SliceError>,
) -> Result<(), crate::SliceError> {
    w.len(values.len())?;
    for value in values {
        f(w, value)?;
    }
    Ok(())
}

fn write_opt<T: ?Sized>(
    w: &mut Writer,
    value: Option<&T>,
    f: impl Fn(&mut Writer, &T) -> Result<(), crate::SliceError>,
) -> Result<(), crate::SliceError> {
    match value {
        None => {
            w.u8(0);
            Ok(())
        }
        Some(value) => {
            w.u8(1);
            f(w, value)
        }
    }
}

fn placement_code(value: CliPlatePlacement) -> u8 {
    match value {
        CliPlatePlacement::Unchanged => 0,
        CliPlatePlacement::Translated => 1,
        CliPlatePlacement::Arranged => 2,
    }
}

fn preset_kind_code(value: ProjectPresetKind) -> u8 {
    match value {
        ProjectPresetKind::Print => 0,
        ProjectPresetKind::Filament => 1,
        ProjectPresetKind::Printer => 2,
    }
}

fn map_mode_code(value: ProjectFilamentMapMode) -> u8 {
    match value {
        ProjectFilamentMapMode::AutoForFlush => 0,
        ProjectFilamentMapMode::AutoForMatch => 1,
        ProjectFilamentMapMode::Manual => 2,
        ProjectFilamentMapMode::NozzleManual => 3,
    }
}

fn custom_mode_code(value: CustomGCodeMode) -> u8 {
    match value {
        CustomGCodeMode::Undef => 0,
        CustomGCodeMode::SingleExtruder => 1,
        CustomGCodeMode::MultiAsSingle => 2,
        CustomGCodeMode::MultiExtruder => 3,
    }
}

pub(super) fn encode(snapshot: &WindowSliceSnapshot) -> Result<Vec<u8>, crate::SliceError> {
    let mut w = Writer::new();
    w.bytes.extend_from_slice(b"ARSH");
    w.u8(1);
    write_archive(&mut w, &snapshot.archive)?;
    write_statistics(&mut w, &snapshot.print_statistics);
    w.f64(snapshot.normal_time);
    w.f32(snapshot.initial_layer_time);
    w.u8(snapshot.timelapse_warning_code);
    w.bool(snapshot.bed_temperature_too_high);
    w.bool(snapshot.nozzle_hrc_too_low);
    w.bool(snapshot.traditional_timelapse_unsupported);
    Ok(w.bytes)
}

fn write_statistics(w: &mut Writer, stats: &PrintStatistics) {
    w.f64(stats.total_extruded_volume);
    w.f64(stats.total_used_filament);
    w.f64(stats.total_weight);
    w.f64(stats.total_cost);
}

fn write_i32_vec(w: &mut Writer, values: &[i32]) -> Result<(), crate::SliceError> {
    write_vec(w, values, |w, value| {
        w.i32(*value);
        Ok(())
    })
}

fn write_i32_vec_opt(w: &mut Writer, values: Option<&[i32]>) -> Result<(), crate::SliceError> {
    write_opt(w, values, write_i32_vec)
}

fn write_archive(w: &mut Writer, archive: &SlicedArchive) -> Result<(), crate::SliceError> {
    if archive.stl_model.is_some() {
        return Err(invalid("plain-model snapshots are not transferable"));
    }
    if archive.arranged_layout.is_some() {
        return Err(invalid("arranged-layout snapshots are not transferable"));
    }
    write_vec(w, &archive.objects, write_object)?;
    write_vec(w, &archive.model_order, |w, value| {
        w.u32(*value);
        Ok(())
    })?;
    write_vec(w, &archive.plate_instances, write_instance)?;
    w.usize(archive.layer_count)?;
    w.str(&archive.filament_color)?;
    w.str(&archive.filament_type)?;
    w.str(&archive.filament_id)?;
    w.f32(archive.nozzle_diameter);
    w.bytes(&archive.project_settings)?;
    w.str(archive.json_bed_type)?;
    w.bool(archive.print_sequence_by_object);
    w.bool(archive.enable_filament_dynamic_map);
    w.bool(archive.has_filament_switcher);
    w.u8(0);
    w.u8(0);
    w.u8(placement_code(archive.cli_plate_placement));
    write_vec(w, &archive.project_presets, |w, preset| {
        w.u8(preset_kind_code(preset.kind));
        w.str(&preset.name)?;
        w.bytes(&preset.bytes)
    })?;
    w.bool(archive.label_object_enabled);
    w.bool(archive.gcode_object_names);
    w.i32(archive.timelapse_type);
    w.bool(archive.support_used);
    w.bool(archive.bbl_printer);
    write_i32_vec_opt(w, archive.saved_single_nozzle_filament_map.as_deref())?;
    write_i32_vec(w, &archive.resolved_filament_map)?;
    write_i32_vec(w, &archive.resolved_volume_map)?;
    write_vec(w, &archive.filament_sequence, |w, value| {
        w.u32(*value);
        Ok(())
    })?;
    write_i32_vec_opt(w, archive.sequence_map.as_deref())?;
    w.u8(map_mode_code(archive.filament_map_mode));
    w.usize(archive.extruder_count)?;
    write_i32_vec_opt(w, archive.saved_filament_maps.as_deref())?;
    write_slice_vectors(w, &archive.slice_info_vectors)?;
    write_opt(w, archive.used_nozzles.as_deref(), |w, values| {
        write_vec(w, values, write_nozzle)
    })?;
    w.i32(archive.first_extruder);
    write_opt(w, archive.wipe_tower.as_ref(), |w, (id, bounds)| {
        w.u32(*id);
        for value in bounds {
            w.f64(*value);
        }
        Ok(())
    })?;
    write_vec(w, &archive.layer_filaments, |w, (filaments, ranges)| {
        write_vec(w, filaments, |w, value| {
            w.u32(*value);
            Ok(())
        })?;
        write_vec(w, ranges, |w, (first, last)| {
            w.u32(*first);
            w.u32(*last);
            Ok(())
        })
    })?;
    write_vec(w, &archive.slice_filaments_info, write_filament)?;
    write_vec(w, &archive.mixed_filaments_info, |w, mixed| {
        w.usize(mixed.id)?;
        w.str(&mixed.filament_type)?;
        w.str(&mixed.color)?;
        w.str(&mixed.components)
    })?;
    write_custom_gcodes(w, &archive.custom_gcodes)?;
    write_opt(w, archive.statistics.as_deref(), |w, value| w.bytes(value))
}

fn write_object(w: &mut Writer, object: &SlicedArchiveObject) -> Result<(), crate::SliceError> {
    w.usize(object.model_index)?;
    w.str(&object.name)?;
    write_vec(w, &object.identify_ids, |w, value| {
        w.u32(*value);
        Ok(())
    })?;
    for value in object.bounds {
        w.f64(value);
    }
    w.f32(object.area);
    w.f32(object.layer_height);
    Ok(())
}

fn write_instance(w: &mut Writer, instance: &PlateInstance) -> Result<(), crate::SliceError> {
    w.usize(instance.model_index)?;
    w.u32(instance.instance_index);
    for value in instance.transform.to_column_major() {
        w.f64(value);
    }
    w.u32(instance.identify_id);
    w.str(&instance.name)?;
    w.bool(instance.skipped);
    Ok(())
}

fn write_slice_vectors(
    w: &mut Writer,
    vectors: &SliceInfoVectors,
) -> Result<(), crate::SliceError> {
    write_i32_vec(w, &vectors.extruder_types)?;
    write_i32_vec(w, &vectors.nozzle_volume_types)?;
    write_vec(w, &vectors.nozzle_diameters, |w, value| {
        w.f64(*value);
        Ok(())
    })?;
    w.bool(vectors.has_multi_nozzle_extruder);
    write_vec(w, &vectors.limit_filament_maps, |w, value| {
        w.u64(*value);
        Ok(())
    })
}

fn write_nozzle(w: &mut Writer, nozzle: &SliceNozzle) -> Result<(), crate::SliceError> {
    w.usize(nozzle.id)?;
    w.usize(nozzle.extruder)?;
    w.str(&nozzle.diameter)?;
    w.str(nozzle.volume)
}

fn write_filament(w: &mut Writer, info: &FilamentInfo) -> Result<(), crate::SliceError> {
    w.u32(info.id);
    w.str(&info.filament_type)?;
    w.str(&info.color)?;
    w.str(&info.filament_id)?;
    write_nozzles(w, &info.nozzle)?;
    w.f64(info.used_m);
    w.f64(info.used_g);
    w.bool(info.used_for_object);
    w.bool(info.used_for_support);
    Ok(())
}

fn write_nozzles(w: &mut Writer, nozzles: &FilamentNozzles) -> Result<(), crate::SliceError> {
    write_vec(w, &nozzles.group_ids, |w, value| w.usize(*value))?;
    w.f64(nozzles.diameter);
    w.str(nozzles.volume)
}

fn write_custom_gcodes(
    w: &mut Writer,
    (plates, pause, template): &(BTreeMap<i32, CustomGCodeInfo>, String, String),
) -> Result<(), crate::SliceError> {
    w.len(plates.len())?;
    for (&plate, info) in plates {
        w.i32(plate);
        w.u8(custom_mode_code(info.mode));
        write_vec(w, &info.gcodes, write_custom_item)?;
    }
    w.str(pause)?;
    w.str(template)
}

fn write_custom_item(w: &mut Writer, item: &CustomGCodeItem) -> Result<(), crate::SliceError> {
    w.f64(item.print_z);
    w.i32(custom_type_code(item.kind));
    w.i32(item.raw_kind);
    w.i32(item.extruder);
    w.str(&item.color)?;
    w.str(&item.extra)
}

fn custom_type_code(value: CustomGCodeType) -> i32 {
    value.number()
}
