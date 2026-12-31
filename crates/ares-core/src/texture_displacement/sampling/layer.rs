use super::super::{DecodedHeightTexture, TextureDisplacementLayer, TextureProjectionMethod};
use super::project::{
    UvTransform, Vec2f, Vec3f, box_plane_xy, box_plane_xz, box_plane_yz, dot, project_cylindrical,
    project_spherical, project_uv_projective, triplanar_weights,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct LayerPoint {
    pub position: Vec3f,
    pub normal: Vec3f,
    pub patch_center: Vec3f,
    pub patch_axis: Vec3f,
    pub lscm_uv: Option<Vec2f>,
}

pub fn sample_layer_height(
    texture: &DecodedHeightTexture,
    layer: &TextureDisplacementLayer,
    point: &LayerPoint,
) -> f32 {
    let LayerPoint {
        position,
        normal,
        patch_center,
        patch_axis,
        lscm_uv,
    } = *point;
    if texture.empty() {
        return 0.0;
    }
    let aspect = if texture.height > 0 {
        texture.width as f32 / texture.height as f32
    } else {
        1.0
    };
    let normalized_uv =
        layer.projection_method == TextureProjectionMethod::ModelUv && lscm_uv.is_some();
    let xf = UvTransform::new(layer, aspect, normalized_uv);
    let sample_at =
        |planar: Vec2f| texture.sample(xf.apply(planar), layer.tile_enabled, layer.tile_method);
    if let Some(uv) = lscm_uv {
        return sample_at(uv);
    }
    match layer.projection_method {
        TextureProjectionMethod::Cylindrical => {
            return sample_at(project_cylindrical(position, patch_center, patch_axis));
        }
        TextureProjectionMethod::Spherical => {
            return sample_at(project_spherical(position, patch_center));
        }
        TextureProjectionMethod::ViewProjected => {
            if layer.view_project_projective {
                let Some(uv) = project_uv_projective(&layer.view_project_matrix, position) else {
                    return 0.0;
                };
                return texture.sample(uv, layer.tile_enabled, layer.tile_method);
            }
            return sample_at([
                dot(position, layer.view_project_right),
                -dot(position, layer.view_project_up),
            ]);
        }
        TextureProjectionMethod::Lscm
        | TextureProjectionMethod::ModelUv
        | TextureProjectionMethod::Triplanar => {}
    }
    let mut w = triplanar_weights(normal);
    let w_sum = w[0] + w[1] + w[2];
    if w_sum < 1e-8 {
        return sample_at(box_plane_xy(position, normal[2]));
    }
    w = [w[0] / w_sum, w[1] / w_sum, w[2] / w_sum];
    w[0] * sample_at(box_plane_yz(position, normal[0]))
        + w[1] * sample_at(box_plane_xz(position, normal[1]))
        + w[2] * sample_at(box_plane_xy(position, normal[2]))
}

pub fn sample_layer_color(
    texture: &DecodedHeightTexture,
    layer: &TextureDisplacementLayer,
    point: &LayerPoint,
) -> Option<Vec3f> {
    let LayerPoint {
        position,
        normal,
        patch_center,
        patch_axis,
        lscm_uv,
    } = *point;
    if !texture.has_color() {
        return None;
    }
    let aspect = if texture.height > 0 {
        texture.width as f32 / texture.height as f32
    } else {
        1.0
    };
    let normalized_uv =
        layer.projection_method == TextureProjectionMethod::ModelUv && lscm_uv.is_some();
    let xf = UvTransform::new(layer, aspect, normalized_uv);
    let sample_at = |planar: Vec2f| {
        texture.sample_color(xf.apply(planar), layer.tile_enabled, layer.tile_method)
    };
    let covered = |planar: Vec2f| -> bool {
        if layer.tile_enabled {
            return true;
        }
        let uv = xf.apply(planar);
        uv[0] >= 0.0 && uv[0] < 1.0 && uv[1] >= 0.0 && uv[1] < 1.0
    };
    if let Some(uv) = lscm_uv {
        if !covered(uv) {
            return None;
        }
        return Some(sample_at(uv));
    }
    match layer.projection_method {
        TextureProjectionMethod::Cylindrical => {
            let p = project_cylindrical(position, patch_center, patch_axis);
            return covered(p).then(|| sample_at(p));
        }
        TextureProjectionMethod::Spherical => {
            let p = project_spherical(position, patch_center);
            return covered(p).then(|| sample_at(p));
        }
        TextureProjectionMethod::ViewProjected => {
            if layer.view_project_projective {
                let uv = project_uv_projective(&layer.view_project_matrix, position)?;
                if !layer.tile_enabled
                    && (uv[0] < 0.0 || uv[0] >= 1.0 || uv[1] < 0.0 || uv[1] >= 1.0)
                {
                    return None;
                }
                return Some(texture.sample_color(uv, layer.tile_enabled, layer.tile_method));
            }
            let p = [
                dot(position, layer.view_project_right),
                -dot(position, layer.view_project_up),
            ];
            return covered(p).then(|| sample_at(p));
        }
        TextureProjectionMethod::Lscm
        | TextureProjectionMethod::ModelUv
        | TextureProjectionMethod::Triplanar => {}
    }
    let mut w = triplanar_weights(normal);
    let w_sum = w[0] + w[1] + w[2];
    if w_sum < 1e-8 {
        let p = box_plane_xy(position, normal[2]);
        return covered(p).then(|| sample_at(p));
    }
    w = [w[0] / w_sum, w[1] / w_sum, w[2] / w_sum];
    let planes = [
        box_plane_yz(position, normal[0]),
        box_plane_xz(position, normal[1]),
        box_plane_xy(position, normal[2]),
    ];
    let mut acc = [0.0f32; 3];
    let mut acc_w = 0.0f32;
    for i in 0..3 {
        if w[i] > 0.0 && covered(planes[i]) {
            let s = sample_at(planes[i]);
            acc[0] += w[i] * s[0];
            acc[1] += w[i] * s[1];
            acc[2] += w[i] * s[2];
            acc_w += w[i];
        }
    }
    if acc_w <= 0.0 {
        return None;
    }
    Some([acc[0] / acc_w, acc[1] / acc_w, acc[2] / acc_w])
}
