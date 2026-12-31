use std::collections::BTreeMap;

use super::super::{
    FilamentInfo, FilamentNozzles, SliceInfoVectors, SliceNozzle, WindowSliceSnapshot,
};
use super::invalid;
mod archive;
use crate::gcode_processor::{CustomGCodeItem, CustomGCodeType};
use crate::project::{CliPlatePlacement, ProjectPresetKind};
use crate::{
    CustomGCodeInfo, CustomGCodeMode, PrintStatistics, ProjectBedType, ProjectFilamentMapMode,
};

struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.bytes.len() - self.pos
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], crate::SliceError> {
        let end = self
            .pos
            .checked_add(len)
            .filter(|&end| end <= self.bytes.len())
            .ok_or_else(|| invalid("truncated snapshot"))?;
        let slice = &self.bytes[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    fn u8(&mut self) -> Result<u8, crate::SliceError> {
        Ok(self.take(1)?[0])
    }

    fn bool(&mut self) -> Result<bool, crate::SliceError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(invalid("invalid boolean")),
        }
    }

    fn u32(&mut self) -> Result<u32, crate::SliceError> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().expect("four bytes"),
        ))
    }

    fn i32(&mut self) -> Result<i32, crate::SliceError> {
        Ok(i32::from_le_bytes(
            self.take(4)?.try_into().expect("four bytes"),
        ))
    }

    fn u64(&mut self) -> Result<u64, crate::SliceError> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().expect("eight bytes"),
        ))
    }

    fn usize(&mut self) -> Result<usize, crate::SliceError> {
        usize::try_from(self.u64()?).map_err(|_| invalid("usize exceeds platform size"))
    }

    fn f32(&mut self) -> Result<f32, crate::SliceError> {
        Ok(f32::from_le_bytes(
            self.take(4)?.try_into().expect("four bytes"),
        ))
    }

    fn f64(&mut self) -> Result<f64, crate::SliceError> {
        Ok(f64::from_le_bytes(
            self.take(8)?.try_into().expect("eight bytes"),
        ))
    }

    fn count(&mut self) -> Result<usize, crate::SliceError> {
        let count = self.u32()? as usize;
        if count > self.remaining() {
            return Err(invalid("length exceeds remaining bytes"));
        }
        Ok(count)
    }

    fn str(&mut self) -> Result<String, crate::SliceError> {
        let len = self.count()?;
        String::from_utf8(self.take(len)?.to_vec()).map_err(|_| invalid("invalid UTF-8"))
    }

    fn bytes(&mut self) -> Result<Vec<u8>, crate::SliceError> {
        let len = self.count()?;
        Ok(self.take(len)?.to_vec())
    }

    fn f64_array<const N: usize>(&mut self) -> Result<[f64; N], crate::SliceError> {
        let mut values = [0.0; N];
        for value in &mut values {
            *value = self.f64()?;
        }
        Ok(values)
    }
}

fn read_vec<T>(
    r: &mut Reader<'_>,
    mut f: impl FnMut(&mut Reader<'_>) -> Result<T, crate::SliceError>,
) -> Result<Vec<T>, crate::SliceError> {
    let count = r.count()?;
    let mut values = Vec::with_capacity(count);
    for _ in 0..count {
        values.push(f(r)?);
    }
    Ok(values)
}

fn read_opt<T>(
    r: &mut Reader<'_>,
    f: impl FnOnce(&mut Reader<'_>) -> Result<T, crate::SliceError>,
) -> Result<Option<T>, crate::SliceError> {
    match r.u8()? {
        0 => Ok(None),
        1 => Ok(Some(f(r)?)),
        _ => Err(invalid("invalid optional tag")),
    }
}

fn placement(id: u8) -> Result<CliPlatePlacement, crate::SliceError> {
    match id {
        0 => Ok(CliPlatePlacement::Unchanged),
        1 => Ok(CliPlatePlacement::Translated),
        2 => Ok(CliPlatePlacement::Arranged),
        _ => Err(invalid("invalid plate placement")),
    }
}

fn preset_kind(id: u8) -> Result<ProjectPresetKind, crate::SliceError> {
    match id {
        0 => Ok(ProjectPresetKind::Print),
        1 => Ok(ProjectPresetKind::Filament),
        2 => Ok(ProjectPresetKind::Printer),
        _ => Err(invalid("invalid project preset kind")),
    }
}

fn map_mode(id: u8) -> Result<ProjectFilamentMapMode, crate::SliceError> {
    match id {
        0 => Ok(ProjectFilamentMapMode::AutoForFlush),
        1 => Ok(ProjectFilamentMapMode::AutoForMatch),
        2 => Ok(ProjectFilamentMapMode::Manual),
        3 => Ok(ProjectFilamentMapMode::NozzleManual),
        _ => Err(invalid("invalid filament map mode")),
    }
}

fn custom_mode(id: u8) -> Result<CustomGCodeMode, crate::SliceError> {
    match id {
        0 => Ok(CustomGCodeMode::Undef),
        1 => Ok(CustomGCodeMode::SingleExtruder),
        2 => Ok(CustomGCodeMode::MultiAsSingle),
        3 => Ok(CustomGCodeMode::MultiExtruder),
        _ => Err(invalid("invalid custom G-code mode")),
    }
}

fn custom_type(number: i32) -> Result<CustomGCodeType, crate::SliceError> {
    match number {
        0 => Ok(CustomGCodeType::ColorChange),
        1 => Ok(CustomGCodeType::PausePrint),
        2 => Ok(CustomGCodeType::ToolChange),
        3 => Ok(CustomGCodeType::Template),
        4 => Ok(CustomGCodeType::Custom),
        5 => Ok(CustomGCodeType::Unknown),
        _ => Err(invalid("invalid custom G-code type")),
    }
}

fn json_bed_type(value: String) -> Result<&'static str, crate::SliceError> {
    [
        ProjectBedType::SupertackPlate,
        ProjectBedType::CoolPlate,
        ProjectBedType::TexturedCoolPlate,
        ProjectBedType::EngineeringPlate,
        ProjectBedType::HighTempPlate,
        ProjectBedType::TexturedPeiPlate,
        ProjectBedType::DefaultPlate,
    ]
    .into_iter()
    .map(crate::project::export::json_bed_type)
    .find(|candidate| *candidate == value)
    .ok_or_else(|| invalid(format!("unknown bed type {value}")))
}

fn volume(value: String) -> Result<&'static str, crate::SliceError> {
    if value.is_empty() {
        return Ok("");
    }
    crate::NozzleVolumeType::TYPE_KEYS
        .iter()
        .copied()
        .find(|candidate| *candidate == value)
        .ok_or_else(|| invalid(format!("unknown nozzle volume {value}")))
}

pub(super) fn decode(bytes: &[u8]) -> Result<WindowSliceSnapshot, crate::SliceError> {
    let mut r = Reader::new(bytes);
    if r.take(4)? != b"ARSH" {
        return Err(invalid("bad magic"));
    }
    if r.u8()? != 1 {
        return Err(invalid("unsupported version"));
    }
    let archive = archive::read_archive(&mut r)?;
    let print_statistics = read_statistics(&mut r)?;
    let snapshot = WindowSliceSnapshot {
        archive,
        print_statistics,
        normal_time: r.f64()?,
        initial_layer_time: r.f32()?,
        timelapse_warning_code: r.u8()?,
        bed_temperature_too_high: r.bool()?,
        nozzle_hrc_too_low: r.bool()?,
        traditional_timelapse_unsupported: r.bool()?,
    };
    if r.remaining() != 0 {
        return Err(invalid("trailing bytes"));
    }
    Ok(snapshot)
}

fn read_statistics(r: &mut Reader<'_>) -> Result<PrintStatistics, crate::SliceError> {
    Ok(PrintStatistics {
        total_extruded_volume: r.f64()?,
        total_used_filament: r.f64()?,
        total_weight: r.f64()?,
        total_cost: r.f64()?,
    })
}

fn read_i32_vec(r: &mut Reader<'_>) -> Result<Vec<i32>, crate::SliceError> {
    read_vec(r, |r| r.i32())
}

fn read_u32_vec(r: &mut Reader<'_>) -> Result<Vec<u32>, crate::SliceError> {
    read_vec(r, |r| r.u32())
}

fn read_i32_vec_opt(r: &mut Reader<'_>) -> Result<Option<Vec<i32>>, crate::SliceError> {
    read_opt(r, read_i32_vec)
}

fn read_slice_vectors(r: &mut Reader<'_>) -> Result<SliceInfoVectors, crate::SliceError> {
    Ok(SliceInfoVectors {
        extruder_types: read_i32_vec(r)?,
        nozzle_volume_types: read_i32_vec(r)?,
        nozzle_diameters: read_vec(r, |r| r.f64())?,
        has_multi_nozzle_extruder: r.bool()?,
        limit_filament_maps: read_vec(r, |r| r.u64())?,
    })
}

fn read_nozzle(r: &mut Reader<'_>) -> Result<SliceNozzle, crate::SliceError> {
    Ok(SliceNozzle {
        id: r.usize()?,
        extruder: r.usize()?,
        diameter: r.str()?,
        volume: volume(r.str()?)?,
    })
}

fn read_filament(r: &mut Reader<'_>) -> Result<FilamentInfo, crate::SliceError> {
    Ok(FilamentInfo {
        id: r.u32()?,
        filament_type: r.str()?,
        color: r.str()?,
        filament_id: r.str()?,
        nozzle: read_nozzles(r)?,
        used_m: r.f64()?,
        used_g: r.f64()?,
        used_for_object: r.bool()?,
        used_for_support: r.bool()?,
    })
}

fn read_nozzles(r: &mut Reader<'_>) -> Result<FilamentNozzles, crate::SliceError> {
    Ok(FilamentNozzles {
        group_ids: read_vec(r, |r| r.usize())?,
        diameter: r.f64()?,
        volume: volume(r.str()?)?,
    })
}

fn read_custom_gcodes(
    r: &mut Reader<'_>,
) -> Result<(BTreeMap<i32, CustomGCodeInfo>, String, String), crate::SliceError> {
    let count = r.count()?;
    let mut plates = BTreeMap::new();
    for _ in 0..count {
        let plate = r.i32()?;
        let mode = custom_mode(r.u8()?)?;
        let gcodes = read_vec(r, read_custom_item)?;
        plates.insert(plate, CustomGCodeInfo { mode, gcodes });
    }
    Ok((plates, r.str()?, r.str()?))
}

fn read_custom_item(r: &mut Reader<'_>) -> Result<CustomGCodeItem, crate::SliceError> {
    Ok(CustomGCodeItem {
        print_z: r.f64()?,
        kind: custom_type(r.i32()?)?,
        raw_kind: r.i32()?,
        extruder: r.i32()?,
        color: r.str()?,
        extra: r.str()?,
    })
}
