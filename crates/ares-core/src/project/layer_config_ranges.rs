use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::{
    ConfigSubstitution, OrcaFloat, SliceError,
    options::{
        ObjectOptionOverrides, RegionOptionOverrides, deserialize_object_model_field,
        deserialize_region_model_field,
    },
};

use super::{
    PackagePath, ProjectArchive,
    domain::ProjectObject,
    xml::{XmlRole, deserialize_xml},
};

const LAYER_CONFIG_RANGES_PATH: &str = "Metadata/layer_config_ranges.xml";
const INVALID_PREFIX: &str = "invalid project layer configuration ranges XML: ";

/// `bbs_3mf.cpp:7994-8048` (`_add_layer_config_ranges_file_to_archive`):
/// regenerates the ranges member from loaded model state. Object ids are
/// 1-based model ordinals; the member is absent when the ptree stays
/// empty (`:8044`). Bounds are ptree attribute doubles
/// (`stream_translator.hpp:98`, `max_digits10` precision).
pub(super) fn write(objects: &[ProjectObject]) -> Result<Option<(String, Vec<u8>)>, SliceError> {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<objects>");
    let mut written = false;
    for (index, object) in objects.iter().enumerate() {
        let ranges = object.layer_config_ranges();
        if ranges.is_empty() {
            continue;
        }
        written = true;
        out.push_str(&format!("\n <object id=\"{}\">", index + 1));
        for range in ranges {
            out.push_str(&format!(
                "\n  <range min_z=\"{}\" max_z=\"{}\">",
                crate::options::format_number_precision(range.min_z(), 17),
                crate::options::format_number_precision(range.max_z(), 17),
            ));
            for (key, value) in range
                .options()
                .map_err(|error| invalid(error.to_string()))?
            {
                out.push_str(&format!(
                    "\n   <option opt_key=\"{}\">{}</option>",
                    quick_xml::escape::escape(&key),
                    quick_xml::escape::escape(&value),
                ));
            }
            out.push_str("\n  </range>");
        }
        out.push_str("\n </object>");
    }
    Ok(written.then(|| {
        out.push_str("\n</objects>");
        (LAYER_CONFIG_RANGES_PATH.to_owned(), out.into_bytes())
    }))
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayerConfigRange {
    min_z: f64,
    max_z: f64,
    layer_height: Option<OrcaFloat>,
    region_overrides: RegionOptionOverrides,
}

impl LayerConfigRange {
    pub(super) fn decode(
        min_z: f64,
        max_z: f64,
        options: impl IntoIterator<Item = (String, String)>,
        mut substitutions: Option<&mut Vec<ConfigSubstitution>>,
    ) -> Result<Self, SliceError> {
        if !min_z.is_finite() || !max_z.is_finite() {
            return Err(SliceError::InvalidInput(
                "range bounds must be finite".into(),
            ));
        }
        let mut layer_height = None;
        let mut region_overrides = RegionOptionOverrides::default();
        for (key, value) in options {
            if key == "layer_height" {
                let mut object_overrides = ObjectOptionOverrides::default();
                deserialize_object_model_field(
                    key,
                    value,
                    &mut object_overrides,
                    &mut region_overrides,
                    substitutions.as_deref_mut(),
                )?;
                layer_height = object_overrides.layer_height;
            } else {
                deserialize_region_model_field(
                    key,
                    value,
                    &mut region_overrides,
                    substitutions.as_deref_mut(),
                )?;
            }
        }
        Ok(Self {
            min_z,
            max_z,
            layer_height,
            region_overrides,
        })
    }

    pub fn min_z(&self) -> f64 {
        self.min_z
    }

    pub fn max_z(&self) -> f64 {
        self.max_z
    }

    pub(crate) fn layer_height(&self) -> Option<OrcaFloat> {
        self.layer_height
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) fn region_overrides(&self) -> &RegionOptionOverrides {
        &self.region_overrides
    }

    /// One range's options in upstream `DynamicConfig::keys()` order
    /// (`Config.cpp:1923-1929` over a `std::map`, `Config.hpp:3119`):
    /// `layer_height` merged into the alphabetical region keys, values
    /// through the config-export serializer (the existing
    /// `ConfigOption::serialize` port).
    pub(crate) fn options(
        &self,
    ) -> Result<BTreeMap<String, String>, crate::options::ConfigValueError> {
        let mut options = crate::options::collect_option_entries(&self.region_overrides)?;
        if let Some(layer_height) = self.layer_height {
            options.insert(
                "layer_height".to_owned(),
                crate::options::serialize_config_value(&layer_height)?.token,
            );
        }
        Ok(options)
    }
}

#[derive(Deserialize)]
#[serde(rename = "objects")]
struct LayerConfigDocument {
    #[serde(rename = "$value", default)]
    objects: Vec<LayerObject>,
}

#[derive(Deserialize)]
struct LayerObject {
    #[serde(rename = "@id", default)]
    id: Option<String>,
    #[serde(rename = "range", default)]
    ranges: Vec<LayerRange>,
}

// Required payload fields are interpreted only after the containing id is accepted.
#[derive(Deserialize)]
struct LayerRange {
    #[serde(rename = "@min_z", default)]
    min_z: String,
    #[serde(rename = "@max_z", default)]
    max_z: String,
    #[serde(rename = "option", default)]
    options: Vec<LayerOption>,
}

#[derive(Deserialize)]
struct LayerOption {
    #[serde(rename = "@opt_key", default)]
    key: String,
    #[serde(rename = "$value", default)]
    contents: Vec<LayerOptionContent>,
}

#[derive(Deserialize)]
enum LayerOptionContent {
    #[serde(rename = "$text")]
    Text(String),
    #[serde(other)]
    Ignored,
}

pub(crate) fn load(
    archive: &mut ProjectArchive<'_>,
    archive_paths: &BTreeSet<PackagePath>,
    objects: &mut [ProjectObject],
    substitutions: &mut Vec<ConfigSubstitution>,
) -> Result<(), SliceError> {
    let Some(document) = read_document(archive, archive_paths)? else {
        return Ok(());
    };
    associate(document, objects, substitutions)
}

pub(crate) fn read_substitutions(
    archive: &mut ProjectArchive<'_>,
    archive_paths: &BTreeSet<PackagePath>,
    substitutions: &mut Vec<ConfigSubstitution>,
) -> Result<(), SliceError> {
    let Some(document) = read_document(archive, archive_paths)? else {
        return Ok(());
    };
    let mut ordinals = BTreeSet::new();
    for object in document.objects {
        let Some(ordinal) = object
            .id
            .as_deref()
            .and_then(|id| crate::project::official_attributes::ptree_i32(id).ok())
            .filter(|ordinal| *ordinal > 0)
        else {
            continue;
        };
        // `bbs_3mf.cpp:3075-3105`: skip duplicate ordinals already populated
        // and only record an ordinal once it yields at least one range.
        if ordinals.contains(&ordinal) {
            continue;
        }
        let ranges = parse_ranges(object.ranges, substitutions)?;
        if !ranges.is_empty() {
            ordinals.insert(ordinal);
        }
    }
    Ok(())
}

fn read_document(
    archive: &mut ProjectArchive<'_>,
    archive_paths: &BTreeSet<PackagePath>,
) -> Result<Option<LayerConfigDocument>, SliceError> {
    let mut paths = archive_paths
        .iter()
        .filter(|path| path.as_str().eq_ignore_ascii_case(LAYER_CONFIG_RANGES_PATH));
    let Some(path) = paths.next().cloned() else {
        return Ok(None);
    };
    if paths.next().is_some() {
        return Err(invalid(format!(
            "ambiguous archive path {LAYER_CONFIG_RANGES_PATH}"
        )));
    }
    let bytes = archive.read(&path)?;
    if bytes.is_empty() {
        return Ok(None);
    }
    let decoded = crate::project::xml::decode_xml_bytes(&bytes).map_err(|error| {
        let message = error.to_string();
        invalid(bounded(&message, 416))
    })?;
    let first_root = std::str::from_utf8(&decoded)
        .ok()
        .and_then(|text| text.find("</objects>"))
        .map_or(decoded.as_ref(), |end| &decoded[..end + "</objects>".len()]);
    deserialize_xml::<LayerConfigDocument>(first_root, XmlRole::LayerConfigRanges)
        .map(Some)
        .map_err(|error| {
            let message = error.to_string();
            let reason = message.strip_prefix(INVALID_PREFIX).unwrap_or(&message);
            if reason.contains("missing or unclosed root element") {
                invalid("No such node (objects)")
            } else {
                invalid(bounded(reason, 416))
            }
        })
}

fn associate(
    document: LayerConfigDocument,
    objects: &mut [ProjectObject],
    substitutions: &mut Vec<ConfigSubstitution>,
) -> Result<(), SliceError> {
    let mut ordinals = BTreeSet::new();
    for object in document.objects {
        let Some(ordinal) = object
            .id
            .as_deref()
            .and_then(|id| crate::project::official_attributes::ptree_i32(id).ok())
            .filter(|ordinal| *ordinal > 0)
        else {
            continue;
        };
        let ordinal = ordinal as usize;
        // `bbs_3mf.cpp:3075-3105`: duplicate ordinals already populated in
        // `m_layer_config_ranges` skip range parsing; empty blocks do not insert.
        if ordinals.contains(&ordinal) {
            continue;
        }

        // `bbs_3mf.cpp:2235-2238,3053-3108`: decode every positive ordinal's
        // ranges (recording substitutions) and ignore ordinals past objects.len().
        let ranges = parse_ranges(object.ranges, substitutions)?;
        if !ranges.is_empty() {
            ordinals.insert(ordinal);
            if ordinal <= objects.len() {
                objects[ordinal - 1].set_layer_config_ranges(ranges);
            }
        }
    }
    Ok(())
}

fn parse_ranges(
    source: Vec<LayerRange>,
    substitutions: &mut Vec<ConfigSubstitution>,
) -> Result<Vec<LayerConfigRange>, SliceError> {
    collect_decoded_ranges(source.into_iter().map(|range| {
        let min_z = parse_bound(&range.min_z, "min_z")?;
        let max_z = parse_bound(&range.max_z, "max_z")?;
        let options = range.options.into_iter().map(|option| {
            let value = option
                .contents
                .into_iter()
                .filter_map(|content| match content {
                    LayerOptionContent::Text(text) => Some(text),
                    LayerOptionContent::Ignored => None,
                })
                .collect();
            (option.key, value)
        });
        LayerConfigRange::decode(min_z, max_z, options, Some(substitutions))
            .map_err(|error| invalid(bounded(&error.to_string(), 416)))
    }))
}

pub(super) fn collect_decoded_ranges(
    source: impl IntoIterator<Item = Result<LayerConfigRange, SliceError>>,
) -> Result<Vec<LayerConfigRange>, SliceError> {
    let mut ranges = Vec::<LayerConfigRange>::new();
    for parsed in source {
        let parsed = parsed?;
        if let Some(index) = ranges
            .iter()
            .position(|old| old.min_z == parsed.min_z && old.max_z == parsed.max_z)
        {
            ranges[index] = parsed;
        } else {
            ranges.push(parsed);
        }
    }
    ranges.sort_by(|left, right| {
        left.min_z
            .total_cmp(&right.min_z)
            .then_with(|| left.max_z.total_cmp(&right.max_z))
    });
    Ok(ranges)
}

fn parse_bound(value: &str, _name: &str) -> Result<f64, SliceError> {
    crate::project::official_attributes::ptree_f64(value)
        .map_err(|_| invalid("conversion of data to type \"double\" failed"))
}

fn invalid(reason: impl std::fmt::Display) -> SliceError {
    SliceError::InvalidInput(format!("{INVALID_PREFIX}{reason}"))
}

fn bounded(value: &str, limit: usize) -> String {
    if value.len() <= limit {
        return value.to_owned();
    }
    let mut end = limit - 3;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}...", &value[..end])
}
