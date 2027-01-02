//! SVG emboss volume bindings (`GLGizmoSVG.cpp`, `EmbossJob.cpp:294-415,1063-1200`).

use wasm_bindgen::prelude::*;

use ares_core::ProjectVolumeType;
use ares_core::plater::{SvgMirrorAxis, SvgSource, SvgVolumeUpdate};

use super::{PlaterSession, js_error};

fn volume_type(name: &str) -> Result<ProjectVolumeType, JsValue> {
    match name {
        "ModelPart" => Ok(ProjectVolumeType::ModelPart),
        "NegativeVolume" => Ok(ProjectVolumeType::NegativeVolume),
        "ParameterModifier" => Ok(ProjectVolumeType::ParameterModifier),
        _ => Err(js_error(format!("unknown SVG volume type {name}"))),
    }
}

fn mirror_axis(name: &str) -> Result<SvgMirrorAxis, JsValue> {
    match name {
        "X" => Ok(SvgMirrorAxis::X),
        "Y" => Ok(SvgMirrorAxis::Y),
        _ => Err(js_error(format!("unknown mirror axis {name}"))),
    }
}

#[wasm_bindgen]
impl PlaterSession {
    #[wasm_bindgen(js_name = addSvgObject)]
    pub fn add_svg_object(
        &mut self,
        data: Vec<u8>,
        path: &str,
        bed_x: Option<f64>,
        bed_y: Option<f64>,
    ) -> Result<u32, JsValue> {
        let bed = match (bed_x, bed_y) {
            (Some(x), Some(y)) => Some([x, y]),
            _ => None,
        };
        self.session
            .add_svg_object(SvgSource::new(&data, path), bed)
            .map(|index| index as u32)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = addSvgVolume)]
    pub fn add_svg_volume(
        &mut self,
        object: usize,
        volume_type_name: &str,
        data: Vec<u8>,
        path: &str,
    ) -> Result<u32, JsValue> {
        self.session
            .add_svg_volume(
                object,
                volume_type(volume_type_name)?,
                SvgSource::new(&data, path),
                None,
            )
            .map(|index| index as u32)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = updateSvgVolume)]
    pub fn update_svg_volume(
        &mut self,
        object: usize,
        volume: usize,
        update_json: &str,
    ) -> Result<bool, JsValue> {
        let update: SvgVolumeUpdate = serde_json::from_str(update_json).map_err(js_error)?;
        self.session
            .update_svg_volume(object, volume, &update)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = changeSvgFile)]
    pub fn change_svg_file(
        &mut self,
        object: usize,
        volume: usize,
        data: Vec<u8>,
        path: &str,
    ) -> Result<bool, JsValue> {
        self.session
            .change_svg_file(object, volume, SvgSource::new(&data, path))
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = saveSvgAs)]
    pub fn save_svg_as(&mut self, object: usize, volume: usize, path: &str) -> Result<(), JsValue> {
        self.session
            .save_svg_as(object, volume, path)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = forgetSvgPath)]
    pub fn forget_svg_path(&mut self, object: usize, volume: usize) -> Result<(), JsValue> {
        self.session
            .forget_svg_path(object, volume)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = bakeSvgVolume)]
    pub fn bake_svg_volume(&mut self, object: usize, volume: usize) -> Result<bool, JsValue> {
        self.session
            .bake_svg_volume(object, volume)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = setSvgVolumeFromSurface)]
    pub fn set_svg_volume_from_surface(
        &mut self,
        object: usize,
        volume: usize,
        distance: Option<f32>,
        previous: Option<f32>,
    ) -> Result<(), JsValue> {
        self.session
            .set_svg_volume_from_surface(object, volume, distance, previous)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = mirrorSvgVolume)]
    pub fn mirror_svg_volume(
        &mut self,
        object: usize,
        volume: usize,
        axis: &str,
    ) -> Result<bool, JsValue> {
        self.session
            .mirror_svg_volume(object, volume, mirror_axis(axis)?)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = setSvgVolumeType)]
    pub fn set_svg_volume_type(
        &mut self,
        object: usize,
        volume: usize,
        type_name: &str,
    ) -> Result<u32, JsValue> {
        self.session
            .set_svg_volume_type(object, volume, volume_type(type_name)?)
            .map(|index| index as u32)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = svgVolumeSettings)]
    pub fn svg_volume_settings(
        &self,
        object: usize,
        volume: usize,
    ) -> Result<Option<String>, JsValue> {
        match self
            .session
            .svg_volume_settings(object, volume)
            .map_err(js_error)?
        {
            Some(settings) => serde_json::to_string(&settings).map(Some).map_err(js_error),
            None => Ok(None),
        }
    }

    #[wasm_bindgen(js_name = svgVolumeFile)]
    pub fn svg_volume_file(&self, object: usize, volume: usize) -> Result<Vec<u8>, JsValue> {
        self.session
            .svg_volume_file(object, volume)
            .map(|data| data.unwrap_or_default())
            .map_err(js_error)
    }
}
