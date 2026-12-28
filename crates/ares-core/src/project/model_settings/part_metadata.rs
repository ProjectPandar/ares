use serde::{Deserialize, Deserializer, de::Error as _};

use crate::{
    SliceError,
    options::{RegionOptionOverrides, deserialize_region_model_field},
    project::numeric::{atof, atoi},
};

use super::{
    MeshStatistics, Metadata, PRECISE_SEAM_CONFIG_PREFIX, PartSettings, is_part_structural_metadata,
};
use crate::project::official_attributes::deserialize_u32;

#[derive(Deserialize)]
struct PartSettingsWire {
    #[serde(rename = "@id", default, deserialize_with = "deserialize_u32")]
    id: u32,
    #[serde(rename = "@subtype", default)]
    subtype: String,
    #[serde(rename = "$value", default)]
    children: Vec<PartChild>,
}

#[derive(Deserialize)]
enum PartChild {
    #[serde(rename = "metadata")]
    Metadata(Metadata),
    #[serde(rename = "mesh_stat")]
    MeshStatistics(MeshStatistics),
    #[serde(other)]
    Other,
}

impl<'de> Deserialize<'de> for PartSettings {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let PartSettingsWire {
            id,
            subtype,
            children,
        } = PartSettingsWire::deserialize(deserializer)?;
        let mut metadata = Vec::new();
        let mut mesh_stat = None;
        for child in children {
            match child {
                PartChild::Metadata(entry) if !entry.key.is_empty() => metadata.push(entry),
                PartChild::MeshStatistics(stat) => mesh_stat = Some(stat),
                PartChild::Metadata(_) | PartChild::Other => {}
            }
        }
        Self::from_ordered_metadata(id, subtype, metadata, mesh_stat).map_err(D::Error::custom)
    }
}

impl PartSettings {
    pub(crate) fn synthetic(id: u32) -> Self {
        Self {
            id,
            subtype: String::new(),
            region_overrides: Default::default(),
            retained_metadata: Vec::new(),
            source_provenance: SourceProvenance::default(),
            other_options: Vec::new(),
            substitutions: Vec::new(),
            dormant_metadata: Vec::new(),
            mesh_stat: None,
            emboss_shape: None,
            text_configuration: None,
        }
    }

    fn from_ordered_metadata(
        id: u32,
        subtype: String,
        metadata: Vec<Metadata>,
        mesh_stat: Option<MeshStatistics>,
    ) -> Result<Self, SliceError> {
        let mut region_overrides = RegionOptionOverrides::default();
        let mut retained_metadata = Vec::with_capacity(metadata.len());
        let mut other_options = Vec::new();
        let mut substitutions = Vec::new();
        let mut dormant_metadata = Vec::new();
        for entry in metadata {
            if entry.key.starts_with(PRECISE_SEAM_CONFIG_PREFIX) {
                dormant_metadata.push(entry);
            } else if is_part_structural_metadata(&entry.key) {
                retained_metadata.push(entry);
            } else if let Some((key, value)) = deserialize_region_model_field(
                entry.key,
                entry.value,
                &mut region_overrides,
                Some(&mut substitutions),
            )? {
                other_options.push(Metadata { key, value });
            }
        }
        let source_provenance = SourceProvenance::read(&retained_metadata);
        Ok(Self {
            id,
            subtype,
            region_overrides,
            retained_metadata,
            source_provenance,
            other_options,
            substitutions,
            dormant_metadata,
            mesh_stat,
            emboss_shape: None,
            text_configuration: None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::project) struct SourceProvenance {
    pub(in crate::project) input_file: String,
    pub(in crate::project) object_index: i32,
    pub(in crate::project) volume_index: i32,
    /// The saved source metadata can be nonfinite; it is not a geometry transform.
    pub(in crate::project) offset: [Option<f64>; 3],
    pub(in crate::project) converted_from_inches: bool,
    pub(in crate::project) converted_from_meters: bool,
}

impl Default for SourceProvenance {
    fn default() -> Self {
        Self {
            input_file: String::new(),
            object_index: -1,
            volume_index: -1,
            offset: [None; 3],
            converted_from_inches: false,
            converted_from_meters: false,
        }
    }
}

impl SourceProvenance {
    /// The part entry of a volume converted from another unit.
    pub(in crate::project) fn unit_metadata(&self) -> Option<Metadata> {
        let key = if self.converted_from_inches {
            "source_in_inches"
        } else if self.converted_from_meters {
            "source_in_meters"
        } else {
            return None;
        };
        Some(Metadata {
            key: key.into(),
            value: "1".into(),
        })
    }

    fn read(metadata: &[Metadata]) -> Self {
        let mut source = Self {
            input_file: String::new(),
            object_index: -1,
            volume_index: -1,
            offset: [None; 3],
            converted_from_inches: false,
            converted_from_meters: false,
        };
        // bbs_3mf.cpp:5440–5455 assigns each field in encounter order.
        for entry in metadata {
            let number = || {
                entry
                    .value
                    .trim_start_matches(|ch: char| ch.is_ascii_whitespace() || ch == '\x0b')
            };
            match entry.key.as_str() {
                "source_file" => source.input_file.clone_from(&entry.value),
                "source_object_id" => source.object_index = atoi(number()),
                "source_volume_id" => source.volume_index = atoi(number()),
                "source_offset_x" => source.offset[0] = Some(atof(number())),
                "source_offset_y" => source.offset[1] = Some(atof(number())),
                "source_offset_z" => source.offset[2] = Some(atof(number())),
                "source_in_inches" => source.converted_from_inches = entry.value == "1",
                "source_in_meters" => source.converted_from_meters = entry.value == "1",
                _ => {}
            }
        }
        source
    }
}
