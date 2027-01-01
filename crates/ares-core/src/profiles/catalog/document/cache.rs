use std::collections::BTreeMap;

use crate::{SliceError, project::raw_settings::RawConfigValue};

use super::{ProfileDocument, VendorIndex, VendorInput, VendorManifest, VendorModelEntry};

mod entries;
mod values;

use entries::{add_entries, read_entries};

const CACHE_MAGIC: u32 = 0x4f52_435a;
const CACHE_VERSION: u32 = 2;

pub(super) fn invalid(message: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(message.into())
}

pub(super) struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> Reader<'a> {
    pub(super) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    pub(super) fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.offset)
    }

    pub(super) fn take(&mut self, len: usize) -> Result<&'a [u8], SliceError> {
        let end = self
            .offset
            .checked_add(len)
            .filter(|end| *end <= self.bytes.len())
            .ok_or_else(|| invalid("truncated preset cache"))?;
        let slice = &self.bytes[self.offset..end];
        self.offset = end;
        Ok(slice)
    }

    pub(super) fn u8(&mut self) -> Result<u8, SliceError> {
        Ok(self.take(1)?[0])
    }

    pub(super) fn u16(&mut self) -> Result<u16, SliceError> {
        let bytes = self.take(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    pub(super) fn u32(&mut self) -> Result<u32, SliceError> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub(super) fn i32(&mut self) -> Result<i32, SliceError> {
        Ok(self.u32()? as i32)
    }

    pub(super) fn u64(&mut self) -> Result<u64, SliceError> {
        let bytes = self.take(8)?;
        Ok(u64::from_le_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    pub(super) fn f64(&mut self) -> Result<f64, SliceError> {
        Ok(f64::from_bits(self.u64()?))
    }

    pub(super) fn boolean(&mut self) -> Result<bool, SliceError> {
        Ok(self.u8()? != 0)
    }

    pub(super) fn string(&mut self) -> Result<String, SliceError> {
        let len = usize::try_from(self.u64()?)
            .map_err(|_| invalid("preset cache string length overflow"))?;
        let bytes = self.take(len)?;
        String::from_utf8(bytes.to_vec()).map_err(|_| invalid("preset cache string is not UTF-8"))
    }

    fn stamp_string(&mut self) -> Result<String, SliceError> {
        let len = self.u64()?;
        if len > 1024 {
            return Err(invalid("preset cache stamp string length out of bounds"));
        }
        let bytes = self.take(
            usize::try_from(len).map_err(|_| invalid("preset cache stamp length overflow"))?,
        )?;
        String::from_utf8(bytes.to_vec()).map_err(|_| invalid("preset cache stamp is not UTF-8"))
    }

    pub(super) fn count(&mut self) -> Result<usize, SliceError> {
        let count =
            usize::try_from(self.u64()?).map_err(|_| invalid("preset cache length overflow"))?;
        if count > self.remaining() {
            return Err(invalid("preset cache length out of bounds"));
        }
        Ok(count)
    }

    pub(super) fn vector<T>(
        &mut self,
        mut read: impl FnMut(&mut Self) -> Result<T, SliceError>,
    ) -> Result<Vec<T>, SliceError> {
        let count = self.count()?;
        let mut values = Vec::with_capacity(count.min(4096));
        for _ in 0..count {
            values.push(read(self)?);
        }
        Ok(values)
    }
}

struct Dictionary {
    keys: Vec<String>,
    types: Vec<u16>,
    enums: Vec<String>,
}

impl Dictionary {
    fn decode(r: &mut Reader) -> Result<Self, SliceError> {
        let keys = r.vector(|r| r.string())?;
        let types = r.vector(|r| r.u16())?;
        let enums = r.vector(|r| r.string())?;
        if keys.len() != types.len() {
            return Err(invalid(
                "preset cache dictionary key and type tables differ",
            ));
        }
        if keys.len() > usize::from(u16::MAX) || enums.len() > usize::from(u16::MAX) {
            return Err(invalid("preset cache dictionary exceeds uint16 indices"));
        }
        if enums.first().is_none_or(|name| !name.is_empty()) {
            return Err(invalid(
                "preset cache dictionary is missing its unnamed enum slot",
            ));
        }
        Ok(Self { keys, types, enums })
    }
}

struct CachedModel {
    id: String,
    name: String,
    model_id: String,
    variants: Vec<String>,
    default_materials: Vec<String>,
    not_support_bed_types: Vec<String>,
}

struct CachedVendor {
    name: String,
    version: String,
    models: Vec<CachedModel>,
}

fn read_vendor(r: &mut Reader) -> Result<CachedVendor, SliceError> {
    let name = r.string()?;
    let _id = r.string()?;
    let version = r.string()?;
    let _config_update_url = r.string()?;
    let _changelog_url = r.string()?;
    let models = r.vector(|r| {
        let id = r.string()?;
        let name = r.string()?;
        let model_id = r.string()?;
        let _technology = r.u8()?;
        let _family = r.string()?;
        let variants = r.vector(|r| r.string())?;
        let default_materials = r.vector(|r| r.string())?;
        let not_support_bed_types = r.vector(|r| r.string())?;
        for _ in 0..9 {
            let _ = r.string()?;
        }
        Ok(CachedModel {
            id,
            name,
            model_id,
            variants,
            default_materials,
            not_support_bed_types,
        })
    })?;
    let _default_filaments = r.vector(|r| r.string())?;
    let _default_sla_materials = r.vector(|r| r.string())?;
    Ok(CachedVendor {
        name,
        version,
        models,
    })
}

fn read_vendor_map(r: &mut Reader, expected_id: &str) -> Result<CachedVendor, SliceError> {
    let count = r.count()?;
    let mut vendor = None;
    for _ in 0..count {
        let key = r.string()?;
        let value = read_vendor(r)?;
        if key == expected_id {
            vendor = Some(value);
        }
    }
    vendor.ok_or_else(|| invalid("preset cache does not carry its own vendor profile"))
}

pub(in crate::profiles) fn decode(
    expected_id: &str,
    bytes: &[u8],
) -> Result<VendorInput, SliceError> {
    if bytes.len() < 20 {
        return Err(invalid("preset cache is too short"));
    }
    let mut header = Reader::new(bytes);
    let magic = header.u32()?;
    let _format_version = header.u32()?;
    let data_size = header.u64()?;
    let checksum = header.u32()?;
    if magic != CACHE_MAGIC {
        return Err(invalid("preset cache has invalid magic"));
    }
    if data_size == 0 || data_size != (bytes.len() - 20) as u64 {
        return Err(invalid("preset cache size does not match its header"));
    }
    let body = &bytes[20..];
    if crc32fast::hash(body) != checksum {
        return Err(invalid("preset cache checksum mismatch"));
    }
    let mut r = Reader::new(body);
    let cache_version = r.u32()?;
    if cache_version != CACHE_VERSION {
        return Err(invalid("unsupported preset cache version"));
    }
    let vendor_name = r.stamp_string()?;
    let vendor_version = r.stamp_string()?;
    if vendor_name != expected_id {
        return Err(invalid("preset cache vendor name does not match its file"));
    }
    if vendor_version.is_empty() {
        return Err(invalid("preset cache vendor version stamp is empty"));
    }
    let dictionary = Dictionary::decode(&mut r)?;
    let vendor = read_vendor_map(&mut r, expected_id)?;
    let process = read_entries(&mut r, &dictionary)?;
    let filament = read_entries(&mut r, &dictionary)?;
    let machine = read_entries(&mut r, &dictionary)?;
    let _parse_errors = r.u64()?;

    let mut files = BTreeMap::new();
    let mut machine_model_list = Vec::new();
    for model in vendor.models {
        let sub_path = format!("machine/{}.json", model.id);
        let fields = BTreeMap::from([
            (
                "nozzle_diameter".into(),
                RawConfigValue::Text(model.variants.join(";")),
            ),
            ("model_id".into(), RawConfigValue::Text(model.model_id)),
            (
                "default_materials".into(),
                RawConfigValue::Text(model.default_materials.join(";")),
            ),
            (
                "not_support_bed_type".into(),
                RawConfigValue::Text(model.not_support_bed_types.join(";")),
            ),
        ]);
        files.insert(
            sub_path.clone(),
            ProfileDocument {
                kind: "machine_model".into(),
                name: model.name,
                inherits: None,
                instantiation: None,
                includes: Vec::new(),
                preserve_default_thumbnails: false,
                legacy_normalized: false,
                source_label: String::new(),
                from_bundle: false,
                complete: false,
                fields,
            },
        );
        machine_model_list.push(VendorModelEntry {
            name: model.id,
            sub_path,
        });
    }
    let mut process_list = Vec::new();
    let mut filament_list = Vec::new();
    let mut machine_list = Vec::new();
    add_entries(process, "process", &mut process_list, &mut files);
    add_entries(filament, "filament", &mut filament_list, &mut files);
    add_entries(machine, "machine", &mut machine_list, &mut files);
    Ok(VendorInput {
        id: expected_id.to_owned(),
        index: VendorIndex {
            name: vendor.name,
            version: vendor.version,
            machine_model_list,
            machine_list,
            process_list,
            filament_list,
        },
        files,
    })
}

impl VendorManifest {
    pub fn parse_cache(id: impl Into<String>, bytes: &[u8]) -> Result<Self, SliceError> {
        let id = id.into();
        let input = decode(&id, bytes)?;
        Ok(Self {
            id,
            index: input.index,
            errors: 0,
        })
    }
}

impl super::super::PresetCatalogHandle {
    pub fn add_vendor_cache(&mut self, expected_id: &str, bytes: &[u8]) -> Result<(), SliceError> {
        self.materialize_lazy()?;
        self.catalog.push_vendor(decode(expected_id, bytes)?)
    }
}
