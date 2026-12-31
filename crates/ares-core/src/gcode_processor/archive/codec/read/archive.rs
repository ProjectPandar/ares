use super::super::super::{MixedFilamentInfo, PlateInstance, SlicedArchive, SlicedArchiveObject};
use super::{
    Reader, invalid, json_bed_type, map_mode, placement, preset_kind, read_custom_gcodes,
    read_filament, read_i32_vec, read_i32_vec_opt, read_nozzle, read_opt, read_slice_vectors,
    read_u32_vec, read_vec,
};
use crate::Transform3d;
use crate::project::ProjectPreset;

pub(super) fn read_archive(r: &mut Reader<'_>) -> Result<SlicedArchive, crate::SliceError> {
    let objects = read_vec(r, read_object)?;
    let model_order = read_u32_vec(r)?;
    let plate_instances = read_vec(r, read_instance)?;
    let layer_count = r.usize()?;
    let filament_color = r.str()?;
    let filament_type = r.str()?;
    let filament_id = r.str()?;
    let nozzle_diameter = r.f32()?;
    let project_settings = r.bytes()?;
    let json_bed_type = json_bed_type(r.str()?)?;
    let print_sequence_by_object = r.bool()?;
    let enable_filament_dynamic_map = r.bool()?;
    let has_filament_switcher = r.bool()?;
    if r.u8()? != 0 || r.u8()? != 0 {
        return Err(invalid("plain-model or arranged snapshot is not supported"));
    }
    let cli_plate_placement = placement(r.u8()?)?;
    let project_presets = read_vec(r, |r| {
        Ok(ProjectPreset {
            kind: preset_kind(r.u8()?)?,
            name: r.str()?,
            bytes: r.bytes()?,
        })
    })?;
    let label_object_enabled = r.bool()?;
    let gcode_object_names = r.bool()?;
    let timelapse_type = r.i32()?;
    let support_used = r.bool()?;
    let bbl_printer = r.bool()?;
    let saved_single_nozzle_filament_map = read_i32_vec_opt(r)?;
    let resolved_filament_map = read_i32_vec(r)?;
    let resolved_volume_map = read_i32_vec(r)?;
    let filament_sequence = read_u32_vec(r)?;
    let sequence_map = read_i32_vec_opt(r)?;
    let filament_map_mode = map_mode(r.u8()?)?;
    let extruder_count = r.usize()?;
    let saved_filament_maps = read_i32_vec_opt(r)?;
    let slice_info_vectors = read_slice_vectors(r)?;
    let used_nozzles = read_opt(r, |r| read_vec(r, read_nozzle))?;
    let first_extruder = r.i32()?;
    let wipe_tower = read_opt(r, |r| {
        let id = r.u32()?;
        let bounds = r.f64_array::<4>()?;
        Ok((id, bounds))
    })?;
    let layer_filaments = read_vec(r, |r| {
        let filaments = read_u32_vec(r)?;
        let ranges = read_vec(r, |r| Ok((r.u32()?, r.u32()?)))?;
        Ok((filaments, ranges))
    })?;
    let slice_filaments_info = read_vec(r, read_filament)?;
    let mixed_filaments_info = read_vec(r, |r| {
        Ok(MixedFilamentInfo {
            id: r.usize()?,
            filament_type: r.str()?,
            color: r.str()?,
            components: r.str()?,
        })
    })?;
    let custom_gcodes = read_custom_gcodes(r)?;
    let statistics = read_opt(r, |r| r.bytes())?;
    Ok(SlicedArchive {
        objects,
        model_order,
        plate_instances,
        layer_count,
        filament_color,
        filament_type,
        filament_id,
        nozzle_diameter,
        project_settings,
        json_bed_type,
        print_sequence_by_object,
        enable_filament_dynamic_map,
        has_filament_switcher,
        stl_model: None,
        arranged_layout: None,
        cli_plate_placement,
        project_presets,
        label_object_enabled,
        gcode_object_names,
        timelapse_type,
        support_used,
        bbl_printer,
        saved_single_nozzle_filament_map,
        resolved_filament_map,
        resolved_volume_map,
        filament_sequence,
        sequence_map,
        filament_map_mode,
        extruder_count,
        saved_filament_maps,
        slice_info_vectors,
        used_nozzles,
        first_extruder,
        wipe_tower,
        layer_filaments,
        slice_filaments_info,
        mixed_filaments_info,
        custom_gcodes,
        statistics,
    })
}

fn read_object(r: &mut Reader<'_>) -> Result<SlicedArchiveObject, crate::SliceError> {
    Ok(SlicedArchiveObject {
        model_index: r.usize()?,
        name: r.str()?,
        identify_ids: read_u32_vec(r)?,
        bounds: r.f64_array::<4>()?,
        area: r.f32()?,
        layer_height: r.f32()?,
    })
}

fn read_instance(r: &mut Reader<'_>) -> Result<PlateInstance, crate::SliceError> {
    let model_index = r.usize()?;
    let instance_index = r.u32()?;
    let matrix = r.f64_array::<16>()?;
    let identify_id = r.u32()?;
    let name = r.str()?;
    let skipped = r.bool()?;
    Ok(PlateInstance {
        model_index,
        instance_index,
        transform: Transform3d::from_column_major(matrix),
        identify_id,
        name,
        skipped,
    })
}
