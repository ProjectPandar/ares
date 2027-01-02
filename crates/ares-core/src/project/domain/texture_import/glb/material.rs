use super::super::TexturedMesh;
use super::super::types::TextureImage;
use super::{array, index};
use crate::SliceError;
use serde_json::Value;

pub(super) fn load_materials(
    doc: &Value,
    bin: &[u8],
    default_key: usize,
    used: &[usize],
    out: &mut TexturedMesh,
) -> Result<(), SliceError> {
    let materials = array(doc, "materials");
    for &key in used {
        if key == default_key {
            out.material_colors.push([1.0_f32, 1.0, 1.0, 1.0]);
            out.material_texture_map.push(-1);
            continue;
        }
        let material = &materials[key];
        let pbr = material.get("pbrMetallicRoughness");
        out.material_colors.push(material_color(pbr));
        let texture_map = material_texture(doc, bin, pbr, out);
        out.material_texture_map.push(texture_map);
    }
    Ok(())
}

fn material_color(pbr: Option<&Value>) -> [f32; 4] {
    pbr.and_then(|p| p.get("baseColorFactor"))
        .and_then(Value::as_array)
        .map_or([1.0, 1.0, 1.0, 1.0], |values| {
            std::array::from_fn(|index| {
                values.get(index).and_then(Value::as_f64).unwrap_or(1.0) as f32
            })
        })
}

fn material_texture(doc: &Value, bin: &[u8], pbr: Option<&Value>, out: &mut TexturedMesh) -> i32 {
    let view = pbr
        .and_then(|p| p.get("baseColorTexture"))
        .and_then(|t| index(t, "index"))
        .and_then(|texture| array(doc, "textures").get(texture))
        .and_then(|texture| index(texture, "source"))
        .and_then(|source| array(doc, "images").get(source))
        .and_then(|image| index(image, "bufferView"))
        .and_then(|view| array(doc, "bufferViews").get(view));
    let Some(view) = view else {
        return -1;
    };
    let start = index(view, "byteOffset").unwrap_or(0);
    let length = index(view, "byteLength").unwrap_or(0);
    let data = bin.get(start..start + length).unwrap_or_default().to_vec();
    if data.is_empty() {
        return -1;
    }
    let texture_map = out.textures.len() as i32;
    out.textures.push(TextureImage {
        width: -1,
        height: -1,
        channels: 0,
        data,
    });
    texture_map
}
