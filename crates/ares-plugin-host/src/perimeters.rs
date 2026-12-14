use ares_core::{
    ExtrusionRole,
    plugin::{
        HookEdit, PerimeterCopy, PerimeterEdit, PerimeterPath, PluginError, PreparedPerimeters,
    },
};
use serde::{Deserialize, Deserializer, Serialize};

use crate::execution;

pub(super) const MAX_JSON_BYTES: usize = 1 << 20;
const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Input {
    object: u64,
    coordinate_scale: f64,
    paths: Vec<Path>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Path {
    id: u64,
    layer: u64,
    region: u64,
    role: ExtrusionRole,
    inset_index: Option<u32>,
    z: f64,
    height: f32,
    mm3_per_mm: f64,
    order: u64,
}

impl TryFrom<&PerimeterPath> for Path {
    type Error = PluginError;

    fn try_from(path: &PerimeterPath) -> Result<Self, Self::Error> {
        if !path.z.is_finite() || !path.height.is_finite() || !path.mm3_per_mm.is_finite() {
            return Err(execution("perimeter input contains a nonfinite value"));
        }
        Ok(Self {
            id: safe_index(path.id)?,
            layer: safe_index(path.layer)?,
            region: safe_index(path.region)?,
            role: path.role,
            inset_index: path.inset_index,
            z: path.z,
            height: path.height,
            mm3_per_mm: path.mm3_per_mm,
            order: safe_index(path.order)?,
        })
    }
}

pub(super) fn encode(input: PreparedPerimeters<'_>) -> Result<Vec<u8>, PluginError> {
    if !input.coordinate_scale.is_finite() {
        return Err(execution(
            "perimeter input contains a nonfinite coordinate scale",
        ));
    }
    // Even a path with the shortest field values takes more than 64 JSON bytes.
    if input.paths.len() > MAX_JSON_BYTES / 64 {
        return Err(execution(
            "JavaScript perimeter input exceeds the size limit",
        ));
    }
    let input = Input {
        object: safe_index(input.object)?,
        coordinate_scale: input.coordinate_scale,
        paths: input
            .paths
            .iter()
            .map(Path::try_from)
            .collect::<Result<_, _>>()?,
    };
    serde_json::to_vec(&input).map_err(|error| PluginError::Execution(error.to_string()))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Edit {
    id: u64,
    #[serde(default, deserialize_with = "present")]
    z: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    height: Option<f32>,
    #[serde(default, deserialize_with = "present")]
    flow_multiplier: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    order: Option<u64>,
    #[serde(default, deserialize_with = "present")]
    duplicate: Option<Duplicate>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Duplicate {
    #[serde(default, deserialize_with = "present")]
    z: Option<f64>,
    #[serde(default, deserialize_with = "present")]
    height: Option<f32>,
    #[serde(default, deserialize_with = "present")]
    flow_multiplier: Option<f64>,
    order: u64,
}

fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    value: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(value).map(Some)
}

pub(super) fn decode(bytes: &[u8]) -> Result<HookEdit, PluginError> {
    let edits: Vec<Edit> = serde_json::from_slice(bytes).map_err(|error| {
        PluginError::Execution(format!("invalid JavaScript perimeter edits: {error}"))
    })?;
    edits
        .into_iter()
        .map(|edit| {
            Ok(PerimeterEdit {
                id: checked_index(edit.id)?,
                z: edit.z,
                height: edit.height,
                flow_multiplier: edit.flow_multiplier,
                order: edit.order.map(checked_index).transpose()?,
                duplicate: edit
                    .duplicate
                    .map(|copy| {
                        Ok(PerimeterCopy {
                            z: copy.z,
                            height: copy.height,
                            flow_multiplier: copy.flow_multiplier,
                            order: checked_index(copy.order)?,
                        })
                    })
                    .transpose()?,
            })
        })
        .collect::<Result<_, _>>()
        .map(HookEdit::ReplacePerimeters)
}

fn safe_index(index: usize) -> Result<u64, PluginError> {
    let index = index as u64;
    if index > MAX_SAFE_INTEGER {
        return Err(execution(
            "perimeter input index exceeds the JavaScript safe integer range",
        ));
    }
    Ok(index)
}

fn checked_index(index: u64) -> Result<usize, PluginError> {
    if index > MAX_SAFE_INTEGER {
        return Err(PluginError::InvalidEdit(
            "perimeter index exceeds the JavaScript safe integer range",
        ));
    }
    usize::try_from(index).map_err(|_| PluginError::InvalidEdit("perimeter index is out of range"))
}
