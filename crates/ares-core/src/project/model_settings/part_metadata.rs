use serde::{Deserialize, Deserializer, de::Error as _};

use crate::{
    SliceError,
    options::{RegionOptionOverrides, deserialize_region_model_field},
    project::numeric::{atof, atoi},
};

use super::{MeshStatistics, Metadata, PartSettings, is_part_structural_metadata};

#[derive(Deserialize)]
struct PartSettingsWire {
    #[serde(rename = "@id")]
    id: u32,
    #[serde(rename = "@subtype")]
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
    #[serde(rename = "shape", alias = "text")]
    ParametricShape,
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
        let mut has_parametric_shape = false;
        for child in children {
            match child {
                PartChild::Metadata(entry) => metadata.push(entry),
                PartChild::MeshStatistics(_) if mesh_stat.is_some() => {
                    return Err(D::Error::duplicate_field("mesh_stat"));
                }
                PartChild::MeshStatistics(stat) => mesh_stat = Some(stat),
                PartChild::ParametricShape => has_parametric_shape = true,
                PartChild::Other => {}
            }
        }
        let mut part = Self::from_ordered_metadata(id, subtype, metadata, mesh_stat)
            .map_err(D::Error::custom)?;
        part.has_parametric_shape = has_parametric_shape;
        Ok(part)
    }
}

impl PartSettings {
    fn from_ordered_metadata(
        id: u32,
        subtype: String,
        metadata: Vec<Metadata>,
        mesh_stat: Option<MeshStatistics>,
    ) -> Result<Self, SliceError> {
        let mut region_overrides = RegionOptionOverrides::default();
        let mut retained_metadata = Vec::with_capacity(metadata.len());
        let mut options = Vec::new();
        for entry in metadata {
            if is_part_structural_metadata(&entry.key) {
                retained_metadata.push(entry);
            } else if let Some((key, value)) =
                deserialize_region_model_field(entry.key, entry.value, &mut region_overrides)?
            {
                options.push(Metadata { key, value });
            }
        }
        let source_provenance = SourceProvenance::read(&retained_metadata)?;
        Ok(Self {
            id,
            subtype,
            region_overrides,
            retained_metadata,
            source_provenance,
            options,
            mesh_stat,
            has_parametric_shape: false,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::project) struct SourceProvenance {
    pub(in crate::project) input_file: String,
    pub(in crate::project) object_index: i32,
    pub(in crate::project) volume_index: i32,
    pub(in crate::project) offset: [f64; 3],
    pub(in crate::project) converted_from_inches: bool,
    pub(in crate::project) converted_from_meters: bool,
}

impl SourceProvenance {
    fn read(metadata: &[Metadata]) -> Result<Self, SliceError> {
        let mut source = Self {
            input_file: String::new(),
            object_index: -1,
            volume_index: -1,
            offset: [0.0; 3],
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
                "source_offset_x" => source.offset[0] = atof(number()),
                "source_offset_y" => source.offset[1] = atof(number()),
                "source_offset_z" => source.offset[2] = atof(number()),
                "source_in_inches" => source.converted_from_inches = entry.value == "1",
                "source_in_meters" => source.converted_from_meters = entry.value == "1",
                _ => {}
            }
        }
        if !source.offset.into_iter().all(f64::is_finite) {
            return Err(SliceError::InvalidInput(
                "invalid project volume metadata: source offsets must be finite".to_owned(),
            ));
        }
        Ok(source)
    }
}
