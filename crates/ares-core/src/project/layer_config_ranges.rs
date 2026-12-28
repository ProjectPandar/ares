use std::collections::{BTreeMap, BTreeSet};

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
    property_tree::{Document, Node, parse},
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
            let min_z = crate::options::format_number_precision(range.min_z(), 17);
            let max_z = crate::options::format_number_precision(range.max_z(), 17);
            let options = range
                .options()
                .map_err(|error| invalid(error.to_string()))?;
            if options.is_empty() {
                out.push_str(&format!("\n  <range min_z=\"{min_z}\" max_z=\"{max_z}\"/>"));
                continue;
            }
            out.push_str(&format!("\n  <range min_z=\"{min_z}\" max_z=\"{max_z}\">"));
            for (key, value) in options {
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
    other_options: BTreeMap<String, String>,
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
        let mut other_options = BTreeMap::new();
        for (key, value) in options {
            if key == "layer_height" {
                let mut object_overrides = ObjectOptionOverrides::default();
                if let Err(error) = deserialize_object_model_field(
                    key.clone(),
                    value.clone(),
                    &mut object_overrides,
                    &mut region_overrides,
                    substitutions.as_deref_mut(),
                ) {
                    if matches!(error, SliceError::ModelConfigParse(_)) {
                        return Err(error);
                    }
                    return Err(SliceError::InvalidInput(format!(
                        "Invalid value provided for parameter {key}: {value}"
                    )));
                }
                layer_height = object_overrides.layer_height;
            } else {
                match deserialize_region_model_field(
                    key.clone(),
                    value.clone(),
                    &mut region_overrides,
                    substitutions.as_deref_mut(),
                ) {
                    Ok(Some((key, value))) => {
                        other_options.insert(key, value);
                    }
                    Ok(None) => {}
                    Err(error @ SliceError::ModelConfigParse(_)) => return Err(error),
                    Err(_) => {
                        return Err(SliceError::InvalidInput(format!(
                            "Invalid value provided for parameter {key}: {value}"
                        )));
                    }
                }
            }
        }
        Ok(Self {
            min_z,
            max_z,
            layer_height,
            region_overrides,
            other_options,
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
        options.extend(
            self.other_options
                .iter()
                .map(|(key, value)| (key.clone(), value.clone())),
        );
        if let Some(layer_height) = self.layer_height {
            options.insert(
                "layer_height".to_owned(),
                crate::options::serialize_config_value(&layer_height)?.token,
            );
        }
        Ok(options)
    }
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
    associate(&document, objects, substitutions)
}

pub(crate) fn read_substitutions(
    archive: &mut ProjectArchive<'_>,
    archive_paths: &BTreeSet<PackagePath>,
    substitutions: &mut Vec<ConfigSubstitution>,
) -> Result<(), SliceError> {
    let Some(document) = read_document(archive, archive_paths)? else {
        return Ok(());
    };
    let root = document.child(b"objects").map_err(invalid)?;
    let mut ordinals = BTreeSet::new();
    for object in &root.children {
        let Some(ordinal) = object_ordinal(object) else {
            continue;
        };
        if ordinals.contains(&ordinal) {
            continue;
        }
        let ranges = parse_ranges(object, substitutions)?;
        if !ranges.is_empty() {
            ordinals.insert(ordinal);
        }
    }
    Ok(())
}

fn read_document(
    archive: &mut ProjectArchive<'_>,
    archive_paths: &BTreeSet<PackagePath>,
) -> Result<Option<Document>, SliceError> {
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
    parse(&bytes).map(Some).map_err(invalid)
}

fn object_ordinal(object: &Node) -> Option<usize> {
    let raw = object.attribute_optional(b"id")?;
    let text = String::from_utf8_lossy(raw);
    crate::project::official_attributes::ptree_i32(&text)
        .ok()
        .filter(|ordinal| *ordinal > 0)
        .map(|ordinal| ordinal as usize)
}

fn associate(
    document: &Document,
    objects: &mut [ProjectObject],
    substitutions: &mut Vec<ConfigSubstitution>,
) -> Result<(), SliceError> {
    let root = document.child(b"objects").map_err(invalid)?;
    let mut ordinals = BTreeSet::new();
    for object in &root.children {
        let Some(ordinal) = object_ordinal(object) else {
            continue;
        };
        if ordinals.contains(&ordinal) {
            continue;
        }
        let ranges = parse_ranges(object, substitutions)?;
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
    object: &Node,
    substitutions: &mut Vec<ConfigSubstitution>,
) -> Result<Vec<LayerConfigRange>, SliceError> {
    collect_decoded_ranges(object.children_named(b"range").map(
        |range| -> Result<LayerConfigRange, SliceError> {
            let min_z = parse_bound(range, b"min_z")?;
            let max_z = parse_bound(range, b"max_z")?;
            let options = range
                .children_named(b"option")
                .map(|option| -> Result<(String, String), SliceError> {
                    let key = option.attribute_text(b"opt_key").map_err(invalid)?;
                    Ok((key, option.text()))
                })
                .collect::<Result<Vec<_>, _>>()?;
            LayerConfigRange::decode(min_z, max_z, options, Some(substitutions)).map_err(|error| {
                match error {
                    SliceError::ModelConfigParse(_) => error,
                    other => invalid(bounded(&other.to_string(), 416)),
                }
            })
        },
    ))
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

fn parse_bound(range: &Node, name: &[u8]) -> Result<f64, SliceError> {
    let raw = range.attribute(name).map_err(invalid)?;
    let text = String::from_utf8_lossy(raw);
    match crate::project::official_attributes::ptree_f64(&text) {
        Ok(value) => Ok(value),
        Err(_) if text.trim().parse::<f64>().is_ok() => Err(invalid(format!(
            "{} must be finite",
            String::from_utf8_lossy(name)
        ))),
        Err(_) => Err(SliceError::ModelConfigParse(
            "conversion of data to type \"double\" failed".to_owned(),
        )),
    }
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
