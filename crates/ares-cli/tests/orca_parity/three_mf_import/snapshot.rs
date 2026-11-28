use ares_core::{ObjectOptionOverrides, RegionOptionOverrides, Transform3d};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn rows(transform: Transform3d) -> [[f64; 4]; 4] {
    let matrix = transform.to_column_major();
    std::array::from_fn(|row| std::array::from_fn(|column| matrix[column * 4 + row]))
}

fn config_values(config: &impl Serialize) -> BTreeMap<String, String> {
    serde_json::to_value(config)
        .unwrap()
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, value)| !value.is_null())
        .map(|(key, value)| {
            (
                key.clone(),
                value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_owned),
            )
        })
        .collect()
}

pub(super) fn model_snapshot(model: &ares_core::Project) -> Value {
    let objects = model.objects().iter().map(|object| {
        let object_overrides: &ObjectOptionOverrides = object.object_overrides();
        let region_overrides: &RegionOptionOverrides = object.region_overrides();
        let mut config = config_values(object_overrides);
        config.extend(config_values(region_overrides));
        let volumes = object.volumes().iter().map(|volume| {
            let config = config_values(volume.region_overrides());
            let mesh = volume.mesh();
            let mut bytes = Vec::with_capacity(mesh.vertices().len() * 12 + mesh.triangles().len() * 12);
            for vertex in mesh.vertices() {
                bytes.extend([vertex.x, vertex.y, vertex.z].into_iter()
                    .flat_map(|coordinate| (coordinate as f32).to_le_bytes()));
            }
            for triangle in mesh.triangles() {
                bytes.extend(triangle.iter().flat_map(|index| index.to_le_bytes()));
            }
            let hex = bytes.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
            json!({"name": volume.name(), "vertices": mesh.vertices().len(), "triangles": mesh.triangles().len(),
                "mesh_canonical_f32le_indices_u32le_hex": hex, "transform": rows(volume.transform()),
                "config_keys": config.keys().collect::<Vec<_>>(), "config_values": config})
        }).collect::<Vec<_>>();
        json!({"name": object.name(), "config_keys": config.keys().collect::<Vec<_>>(),
            "config_values": config, "volumes": volumes,
            "instances": object.instances().iter().map(|instance| rows(instance.transform())).collect::<Vec<_>>()})
    }).collect::<Vec<_>>();
    json!({"object_count": objects.len(),
        "volume_count": model.objects().iter().map(|object| object.volumes().len()).sum::<usize>(),
        "instance_count": model.objects().iter().map(|object| object.instances().len()).sum::<usize>(),
        "objects": objects})
}
