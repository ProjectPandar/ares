//! Native `from_json` reader (`Print.cpp:6260-6615`).

use serde_json::{Map, Value};

use super::{
    error::SliceDataError,
    model::{
        SliceDataBBox, SliceDataEntity, SliceDataExPolygon, SliceDataFirstLayerGroup,
        SliceDataLayer, SliceDataLayerRegion, SliceDataObject, SliceDataPath, SliceDataPoint,
        SliceDataSurface, SliceDataTarget,
    },
};

mod support;
use support::read_support_layer;

type Obj = Map<String, Value>;

pub(in crate::project_slice) fn read_object(
    bytes: &[u8],
    target: &SliceDataTarget,
) -> Result<SliceDataObject, SliceDataError> {
    let value: Value = serde_json::from_slice(bytes)
        .map_err(|error| SliceDataError::MalformedJson(error.to_string()))?;
    let root = object(&value, "root")?;
    let name = string_field(root, "name")?.to_owned();
    let identify_id = u64_field(root, "identify_id")?;
    let mut layers = Vec::new();
    for (index, value) in array_field(root, "layers")?.iter().enumerate() {
        layers.push(read_layer(value, target, index)?);
    }
    let mut support_layers = Vec::new();
    for (index, value) in array_field(root, "support_layers")?.iter().enumerate() {
        support_layers.push(read_support_layer(value, target, index)?);
    }
    let mut first_layer_groups = Vec::new();
    for value in array_field(root, "first_layer_groups")? {
        first_layer_groups.push(read_group(value, target)?);
    }
    Ok(SliceDataObject {
        name,
        identify_id,
        layers,
        support_layers,
        first_layer_groups,
    })
}

fn read_layer(
    value: &Value,
    target: &SliceDataTarget,
    layer: usize,
) -> Result<SliceDataLayer, SliceDataError> {
    let obj = object(value, "layer")?;
    let print_z = float_field(obj, "print_z")?;
    let height = float_field(obj, "height")?;
    let slice_z = float_field(obj, "slice_z")?;
    let layer_id = layer_id_field(obj, "layer_id")?;
    let sliced_polygons = expolygon_array(obj, "sliced_polygons")?;
    let sliced_bboxes = bbox_array(obj, "sliced_bboxes")?;
    let overhang_polygons = expolygon_array(obj, "overhang_polygons")?;
    let overhang_bbox = read_bbox(field(obj, "overhang_bbox")?, "overhang_bbox")?;
    let mut layer_regions = Vec::new();
    for (region, value) in array_field(obj, "layer_regions")?.iter().enumerate() {
        layer_regions.push(read_region(value, target, (layer, region, print_z))?);
    }
    Ok(SliceDataLayer {
        print_z,
        height,
        slice_z,
        layer_id,
        sliced_polygons,
        sliced_bboxes,
        overhang_polygons,
        overhang_bbox,
        layer_regions,
    })
}

fn read_region(
    value: &Value,
    target: &SliceDataTarget,
    (layer, region, print_z): (usize, usize, f64),
) -> Result<SliceDataLayerRegion, SliceDataError> {
    let obj = object(value, "layer_region")?;
    let config_hash = u64_field(obj, "config_hash")?;
    if !target.region_hashes.contains(&config_hash) {
        return Err(SliceDataError::RegionHashMismatch {
            layer,
            region,
            print_z,
            hash: config_hash,
        });
    }
    let unsupported_bridge_edges = {
        let mut edges = Vec::new();
        for value in array_field(obj, "unsupported_bridge_edges")? {
            let points = read_polyline(value, "unsupported_bridge_edges")?;
            edges.push(super::model::SliceDataPolyline {
                points,
                arc_fitting: Vec::new(),
            });
        }
        edges
    };
    if !unsupported_bridge_edges.is_empty() {
        return Err(SliceDataError::UnsupportedBridgeEdges);
    }
    Ok(SliceDataLayerRegion {
        config_hash,
        slices: surface_array(obj, "slices")?,
        raw_slices: expolygon_array(obj, "raw_slices")?,
        thin_fills: entity_collection(field(obj, "thin_fills")?, "thin_fills")?,
        fill_expolygons: expolygon_array(obj, "fill_expolygons")?,
        fill_surfaces: surface_array(obj, "fill_surfaces")?,
        fill_no_overlap_expolygons: expolygon_array(obj, "fill_no_overlap_expolygons")?,
        unsupported_bridge_edges,
        perimeters: entity_collection(field(obj, "perimeters")?, "perimeters")?,
        fills: entity_collection(field(obj, "fills")?, "fills")?,
    })
}

fn read_group(
    value: &Value,
    target: &SliceDataTarget,
) -> Result<SliceDataFirstLayerGroup, SliceDataError> {
    let obj = object(value, "first_layer_group")?;
    let group_id = u64_field(obj, "group_id")?;
    let mut volume_ids = Vec::new();
    for value in array_field(obj, "volume_ids")? {
        // `Print.cpp:7086-7099`: cached `volume_ids` are indexes into the
        // target object's volume vector, not `ModelVolume::id` values.
        let index = usize_value(value, "volume_ids")?;
        if index >= target.volume_count {
            return Err(SliceDataError::InvalidVolumeIndex {
                index,
                volume_count: target.volume_count,
            });
        }
        volume_ids.push(index);
    }
    let mut slices = Vec::new();
    for value in array_field(obj, "slices")? {
        slices.push(read_expolygon(value, "slices")?);
    }
    Ok(SliceDataFirstLayerGroup {
        group_id,
        volume_ids,
        slices,
    })
}

fn entity_collection(value: &Value, field_name: &str) -> Result<SliceDataEntity, SliceDataError> {
    let obj = object(value, field_name)?;
    let no_sort = bool_field(obj, "no_sort")?;
    let mut entities = Vec::new();
    for value in array_field(obj, "entities")? {
        entities.push(read_entity(value, field_name)?);
    }
    Ok(SliceDataEntity::Collection { no_sort, entities })
}

fn read_entity(value: &Value, field_name: &str) -> Result<SliceDataEntity, SliceDataError> {
    let obj = object(value, field_name)?;
    let kind = string_field(obj, "entity_type")?;
    match kind {
        "collection" => entity_collection(value, field_name),
        "loop" => {
            let loop_role = u8_field(obj, "loop_role")?;
            let mut paths = Vec::new();
            for value in array_field(obj, "paths")? {
                paths.push(read_path(value, "paths")?);
            }
            Ok(SliceDataEntity::Loop { loop_role, paths })
        }
        "multipath" => {
            let mut paths = Vec::new();
            for value in array_field(obj, "paths")? {
                paths.push(read_path(value, "paths")?);
            }
            Ok(SliceDataEntity::MultiPath(paths))
        }
        "path" => {
            let paths = array_field(obj, "paths")?;
            let first = paths
                .first()
                .ok_or_else(|| SliceDataError::MissingField("paths[0]".to_owned()))?;
            Ok(SliceDataEntity::Path(vec![read_path(first, "paths")?]))
        }
        other => Err(SliceDataError::UnknownEntityType(other.to_owned())),
    }
}

fn read_path(value: &Value, field_name: &str) -> Result<SliceDataPath, SliceDataError> {
    let obj = object(value, field_name)?;
    let points = read_polyline(field(obj, "polyline")?, "polyline")?;
    let polyline = points
        .into_iter()
        .map(|point| [point.x, point.y, 0])
        .collect();
    Ok(SliceDataPath {
        polyline,
        mm3_per_mm: float_field(obj, "mm3_per_mm")?,
        width: f32_field(obj, "width")?,
        height: f32_field(obj, "height")?,
        role: u8_field(obj, "role")?,
        no_extrusion: bool_field(obj, "no_extrusion")?,
    })
}

/// `Print.cpp:6345-6353`: the reader accepts only `{points, arc_fitting}`;
/// a Native-exported `Polyline3` array is a wrong-type load failure.
fn read_polyline(value: &Value, field_name: &str) -> Result<Vec<SliceDataPoint>, SliceDataError> {
    let obj = object(value, field_name)?;
    let points = read_points(field(obj, "points")?, "points")?;
    for fitting in array_field(obj, "arc_fitting")? {
        let fitting = object(fitting, "arc_fitting")?;
        let _ = u64_field(fitting, "start_index")?;
        let _ = u64_field(fitting, "end_index")?;
        let _ = u64_field(fitting, "path_type")?;
        if let Some(data) = fitting.get("arc_data")
            && !data.is_object()
        {
            return Err(wrong("arc_data", "object"));
        }
    }
    Ok(points)
}

fn read_points(value: &Value, field_name: &str) -> Result<Vec<SliceDataPoint>, SliceDataError> {
    let values = array(value, field_name)?;
    let mut points = Vec::with_capacity(values.len() / 2);
    for pair in values.as_chunks::<2>().0 {
        let [x, y] = pair;
        points.push(SliceDataPoint {
            x: int(x, field_name)?,
            y: int(y, field_name)?,
        });
    }
    Ok(points)
}

fn read_bbox(value: &Value, field_name: &str) -> Result<SliceDataBBox, SliceDataError> {
    let values = array(value, field_name)?;
    if values.len() < 4 {
        return Err(wrong(field_name, "four integers"));
    }
    Ok(SliceDataBBox([
        int(&values[0], field_name)?,
        int(&values[1], field_name)?,
        int(&values[2], field_name)?,
        int(&values[3], field_name)?,
    ]))
}

fn read_expolygon(value: &Value, field_name: &str) -> Result<SliceDataExPolygon, SliceDataError> {
    let obj = object(value, field_name)?;
    let contour = read_points(field(obj, "contour")?, "contour")?;
    let mut holes = Vec::new();
    for value in array_field(obj, "holes")? {
        holes.push(read_points(value, "holes")?);
    }
    Ok(SliceDataExPolygon { contour, holes })
}

fn read_surface(value: &Value, field_name: &str) -> Result<SliceDataSurface, SliceDataError> {
    let obj = object(value, field_name)?;
    Ok(SliceDataSurface {
        expolygon: read_expolygon(field(obj, "expolygon")?, "expolygon")?,
        surface_type: u8_field(obj, "surface_type")?,
        thickness: float_field(obj, "thickness")?,
        thickness_layers: u16_field(obj, "thickness_layers")?,
        bridge_angle: float_field(obj, "bridge_angle")?,
        extra_perimeters: u16_field(obj, "extra_perimeters")?,
    })
}

fn expolygon_array(obj: &Obj, key: &str) -> Result<Vec<SliceDataExPolygon>, SliceDataError> {
    array_field(obj, key)?
        .iter()
        .map(|value| read_expolygon(value, key))
        .collect()
}

fn surface_array(obj: &Obj, key: &str) -> Result<Vec<SliceDataSurface>, SliceDataError> {
    array_field(obj, key)?
        .iter()
        .map(|value| read_surface(value, key))
        .collect()
}

fn bbox_array(obj: &Obj, key: &str) -> Result<Vec<SliceDataBBox>, SliceDataError> {
    array_field(obj, key)?
        .iter()
        .map(|value| read_bbox(value, key))
        .collect()
}

fn wrong(field_name: &str, expected: &str) -> SliceDataError {
    SliceDataError::WrongType(format!("{field_name} must be {expected}"))
}

fn object<'a>(value: &'a Value, field_name: &str) -> Result<&'a Obj, SliceDataError> {
    value.as_object().ok_or_else(|| wrong(field_name, "object"))
}

fn array<'a>(value: &'a Value, field_name: &str) -> Result<&'a Vec<Value>, SliceDataError> {
    value.as_array().ok_or_else(|| wrong(field_name, "array"))
}

fn field<'a>(obj: &'a Obj, key: &str) -> Result<&'a Value, SliceDataError> {
    obj.get(key)
        .ok_or_else(|| SliceDataError::MissingField(key.to_owned()))
}

fn array_field<'a>(obj: &'a Obj, key: &str) -> Result<&'a Vec<Value>, SliceDataError> {
    array(field(obj, key)?, key)
}

fn string_field<'a>(obj: &'a Obj, key: &str) -> Result<&'a str, SliceDataError> {
    field(obj, key)?
        .as_str()
        .ok_or_else(|| wrong(key, "string"))
}

fn bool_field(obj: &Obj, key: &str) -> Result<bool, SliceDataError> {
    field(obj, key)?
        .as_bool()
        .ok_or_else(|| wrong(key, "boolean"))
}

fn int(value: &Value, field_name: &str) -> Result<i64, SliceDataError> {
    if let Some(value) = value.as_i64() {
        return Ok(value);
    }
    if let Some(value) = value.as_u64() {
        return i64::try_from(value).map_err(|_| wrong(field_name, "signed 64-bit integer"));
    }
    Err(wrong(field_name, "integer"))
}

fn u64_value(value: &Value, field_name: &str) -> Result<u64, SliceDataError> {
    if let Some(value) = value.as_u64() {
        return Ok(value);
    }
    if let Some(value) = value.as_i64()
        && value >= 0
    {
        return Ok(value as u64);
    }
    Err(wrong(field_name, "unsigned integer"))
}

fn usize_value(value: &Value, field_name: &str) -> Result<usize, SliceDataError> {
    usize::try_from(u64_value(value, field_name)?).map_err(|_| wrong(field_name, "index"))
}

fn u64_field(obj: &Obj, key: &str) -> Result<u64, SliceDataError> {
    u64_value(field(obj, key)?, key)
}

fn layer_id_field(obj: &Obj, key: &str) -> Result<usize, SliceDataError> {
    let value = u64_field(obj, key)?;
    let value = usize::try_from(value).map_err(|_| wrong(key, "signed 32-bit integer"))?;
    i32::try_from(value).map_err(|_| wrong(key, "signed 32-bit integer"))?;
    Ok(value)
}

fn u8_field(obj: &Obj, key: &str) -> Result<u8, SliceDataError> {
    u8::try_from(u64_field(obj, key)?).map_err(|_| wrong(key, "u8"))
}

fn u16_field(obj: &Obj, key: &str) -> Result<u16, SliceDataError> {
    u16::try_from(u64_field(obj, key)?).map_err(|_| wrong(key, "u16"))
}

fn float_field(obj: &Obj, key: &str) -> Result<f64, SliceDataError> {
    let value = field(obj, key)?;
    let value = value.as_f64().ok_or_else(|| wrong(key, "number"))?;
    if !value.is_finite() {
        return Err(SliceDataError::NonFinite(key.to_owned()));
    }
    Ok(value)
}

fn f32_field(obj: &Obj, key: &str) -> Result<f32, SliceDataError> {
    let value = float_field(obj, key)? as f32;
    if !value.is_finite() {
        return Err(SliceDataError::NonFinite(key.to_owned()));
    }
    Ok(value)
}
