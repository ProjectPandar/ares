use super::error::{SliceDataError, SliceDataFormat};
use super::json::{self, Value};
use super::model::{
    SliceDataBBox, SliceDataEntity, SliceDataExPolygon, SliceDataFirstLayerGroup, SliceDataLayer,
    SliceDataLayerRegion, SliceDataObject, SliceDataPath, SliceDataPoint, SliceDataSupportLayer,
    SliceDataSurface,
};

pub fn export_slicedata(
    object: &SliceDataObject,
    format: SliceDataFormat,
) -> Result<Vec<u8>, SliceDataError> {
    if object
        .layers
        .iter()
        .flat_map(|layer| &layer.layer_regions)
        .any(|region| !region.unsupported_bridge_edges.is_empty())
    {
        return Err(SliceDataError::UnsupportedBridgeEdges);
    }
    let value = object_json(object)?;
    let mut bytes = json::dump(&value, format)?.into_bytes();
    bytes.push(b'\n');
    Ok(bytes)
}

fn object_json(object: &SliceDataObject) -> Result<Value, SliceDataError> {
    Ok(Value::object([
        ("name", Value::string(object.name.clone())),
        ("identify_id", Value::uint(object.identify_id)),
        (
            "layers",
            Value::array(
                object
                    .layers
                    .iter()
                    .map(layer_json)
                    .collect::<Result<Vec<_>, _>>()?,
            ),
        ),
        (
            "support_layers",
            Value::array(
                object
                    .support_layers
                    .iter()
                    .map(support_layer_json)
                    .collect::<Result<Vec<_>, _>>()?,
            ),
        ),
        (
            "first_layer_groups",
            Value::array(object.first_layer_groups.iter().map(group_json)),
        ),
    ]))
}

fn layer_json(layer: &SliceDataLayer) -> Result<Value, SliceDataError> {
    Ok(Value::object(layer_fields(layer)?))
}

fn layer_fields(layer: &SliceDataLayer) -> Result<Vec<(&'static str, Value)>, SliceDataError> {
    Ok(vec![
        ("print_z", Value::float(layer.print_z)),
        ("height", Value::float(layer.height)),
        ("slice_z", Value::float(layer.slice_z)),
        ("layer_id", Value::uint(layer.layer_id as u64)),
        (
            "sliced_polygons",
            Value::array(layer.sliced_polygons.iter().map(expolygon_json)),
        ),
        (
            "sliced_bboxes",
            Value::array(layer.sliced_bboxes.iter().map(bbox_json)),
        ),
        (
            "overhang_polygons",
            Value::array(layer.overhang_polygons.iter().map(expolygon_json)),
        ),
        ("overhang_bbox", bbox_json(&layer.overhang_bbox)),
        (
            "layer_regions",
            Value::array(
                layer
                    .layer_regions
                    .iter()
                    .map(region_json)
                    .collect::<Result<Vec<_>, _>>()?,
            ),
        ),
    ])
}

fn support_layer_json(support: &SliceDataSupportLayer) -> Result<Value, SliceDataError> {
    let mut fields = layer_fields(&support.layer)?;
    fields.push(("interface_id", Value::uint(support.interface_id as u64)));
    fields.push(("support_type", Value::int(support.support_type)));
    fields.push((
        "support_islands",
        Value::array(support.support_islands.iter().map(expolygon_json)),
    ));
    fields.push(("support_fills", entity_json(&support.support_fills)?));
    Ok(Value::object(fields))
}

fn region_json(region: &SliceDataLayerRegion) -> Result<Value, SliceDataError> {
    Ok(Value::object([
        ("config_hash", Value::uint(region.config_hash)),
        (
            "slices",
            Value::array(
                region
                    .slices
                    .iter()
                    .map(surface_json)
                    .collect::<Result<Vec<_>, _>>()?,
            ),
        ),
        (
            "raw_slices",
            Value::array(region.raw_slices.iter().map(expolygon_json)),
        ),
        ("thin_fills", entity_json(&region.thin_fills)?),
        (
            "fill_expolygons",
            Value::array(region.fill_expolygons.iter().map(expolygon_json)),
        ),
        (
            "fill_surfaces",
            Value::array(
                region
                    .fill_surfaces
                    .iter()
                    .map(surface_json)
                    .collect::<Result<Vec<_>, _>>()?,
            ),
        ),
        (
            "fill_no_overlap_expolygons",
            Value::array(region.fill_no_overlap_expolygons.iter().map(expolygon_json)),
        ),
        ("unsupported_bridge_edges", Value::Array(Vec::new())),
        ("perimeters", entity_json(&region.perimeters)?),
        ("fills", entity_json(&region.fills)?),
    ]))
}

fn surface_json(surface: &SliceDataSurface) -> Result<Value, SliceDataError> {
    Ok(Value::object([
        ("expolygon", expolygon_json(&surface.expolygon)),
        ("surface_type", Value::uint(u64::from(surface.surface_type))),
        ("thickness", Value::float(surface.thickness)),
        (
            "thickness_layers",
            Value::uint(u64::from(surface.thickness_layers)),
        ),
        ("bridge_angle", Value::float(surface.bridge_angle)),
        (
            "extra_perimeters",
            Value::uint(u64::from(surface.extra_perimeters)),
        ),
    ]))
}

fn entity_json(entity: &SliceDataEntity) -> Result<Value, SliceDataError> {
    match entity {
        SliceDataEntity::Path(paths) => Ok(Value::object([
            ("entity_type", Value::string("path")),
            ("paths", Value::array(paths.iter().map(path_json))),
        ])),
        SliceDataEntity::MultiPath(paths) => Ok(Value::object([
            ("entity_type", Value::string("multipath")),
            ("paths", Value::array(paths.iter().map(path_json))),
        ])),
        SliceDataEntity::Loop { loop_role, paths } => Ok(Value::object([
            ("entity_type", Value::string("loop")),
            ("loop_role", Value::uint(u64::from(*loop_role))),
            ("paths", Value::array(paths.iter().map(path_json))),
        ])),
        SliceDataEntity::Collection { no_sort, entities } => Ok(Value::object([
            ("entity_type", Value::string("collection")),
            ("no_sort", Value::bool(*no_sort)),
            (
                "entities",
                Value::array(
                    entities
                        .iter()
                        .map(entity_json)
                        .collect::<Result<Vec<_>, _>>()?,
                ),
            ),
        ])),
    }
}

fn path_json(path: &SliceDataPath) -> Value {
    Value::object([
        (
            "polyline",
            Value::array(path.polyline.iter().map(point3_json)),
        ),
        ("mm3_per_mm", Value::float(path.mm3_per_mm)),
        ("width", Value::float(f64::from(path.width))),
        ("height", Value::float(f64::from(path.height))),
        ("role", Value::uint(u64::from(path.role))),
        ("no_extrusion", Value::bool(path.no_extrusion)),
    ])
}

fn point3_json(point: &[i64; 3]) -> Value {
    Value::array([
        Value::int(point[0]),
        Value::int(point[1]),
        Value::int(point[2]),
    ])
}

fn group_json(group: &SliceDataFirstLayerGroup) -> Value {
    Value::object([
        ("group_id", Value::uint(group.group_id)),
        (
            "volume_ids",
            Value::array(group.volume_ids.iter().map(|id| Value::uint(*id as u64))),
        ),
        (
            "slices",
            Value::array(group.slices.iter().map(expolygon_json)),
        ),
    ])
}

fn expolygon_json(expolygon: &SliceDataExPolygon) -> Value {
    Value::object([
        ("contour", polygon_json(&expolygon.contour)),
        (
            "holes",
            Value::array(expolygon.holes.iter().map(|hole| polygon_json(hole))),
        ),
    ])
}

fn polygon_json(points: &[SliceDataPoint]) -> Value {
    let mut values = Vec::with_capacity(points.len() * 2);
    for point in points {
        values.push(Value::int(point.x));
        values.push(Value::int(point.y));
    }
    Value::Array(values)
}

fn bbox_json(bbox: &SliceDataBBox) -> Value {
    Value::array(bbox.0.iter().map(|value| Value::int(*value)))
}
