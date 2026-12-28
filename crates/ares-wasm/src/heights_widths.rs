use crate::VertexBuffers;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
impl VertexBuffers {
    /// Float32Array stride2: `[height, width]` of each vertex,
    /// `ViewerImpl::heights_widths` (ViewerImpl.cpp:954-968) at the default radii.
    #[wasm_bindgen(js_name = heightsWidthsRange)]
    pub fn heights_widths_range(&self, first: u32, count: u32) -> Result<Vec<f32>, JsError> {
        let range = self.vertex_range(first, count)?;
        Ok(self.viewer.heights_widths_range(range).into_flattened())
    }

    /// Float32Array stride3: `ViewerImpl::positions` (ViewerImpl.cpp:945-952).
    #[wasm_bindgen(js_name = segmentPositionsRange)]
    pub fn segment_positions_range(&self, first: u32, count: u32) -> Result<Vec<f32>, JsError> {
        let range = self.vertex_range(first, count)?;
        Ok(self.viewer.positions_range(range).into_flattened())
    }

    /// Float32Array: join angles using global neighbors (ViewerImpl.cpp:928-934,979-980).
    #[wasm_bindgen(js_name = segmentAnglesRange)]
    pub fn segment_angles_range(&self, first: u32, count: u32) -> Result<Vec<f32>, JsError> {
        let range = self.vertex_range(first, count)?;
        Ok(self.viewer.angles_range(range))
    }

    /// Float32Array stride4: `[x, y, z, layer_id + (is_joint ? 0.5 : 0.0)]`
    /// (`ViewerImpl.cpp:1084-1090`).
    #[wasm_bindgen(js_name = positionsVec4Range)]
    pub fn positions_vec4_range(&self, first: u32, count: u32) -> Result<Vec<f32>, JsError> {
        let range = self.vertex_range(first, count)?;
        Ok(self.viewer.positions_vec4_range(range).into_flattened())
    }

    /// Float32Array stride4: `[height, width, angle, depth_bias]`
    /// (`ViewerImpl.cpp:1093-1116`).
    #[wasm_bindgen(js_name = heightsWidthsAnglesRange)]
    pub fn heights_widths_angles_range(&self, first: u32, count: u32) -> Result<Vec<f32>, JsError> {
        let range = self.vertex_range(first, count)?;
        Ok(self
            .viewer
            .heights_widths_angles_range(range)
            .into_flattened())
    }

    /// `ViewerImpl::get_travels_radius` (`ViewerImpl.hpp:169`).
    #[wasm_bindgen(getter, js_name = travelsRadius)]
    pub fn travels_radius(&self) -> f32 {
        self.viewer.get_travels_radius()
    }

    /// `ViewerImpl::set_travels_radius` (`ViewerImpl.cpp:1648-1652`).
    #[wasm_bindgen(js_name = setTravelsRadius)]
    pub fn set_travels_radius(&mut self, radius: f32) {
        self.viewer.set_travels_radius(radius);
    }

    /// `ViewerImpl::get_wipes_radius` (`ViewerImpl.hpp:171`).
    #[wasm_bindgen(getter, js_name = wipesRadius)]
    pub fn wipes_radius(&self) -> f32 {
        self.viewer.get_wipes_radius()
    }

    /// `ViewerImpl::set_wipes_radius` (`ViewerImpl.cpp:1654-1658`).
    #[wasm_bindgen(js_name = setWipesRadius)]
    pub fn set_wipes_radius(&mut self, radius: f32) {
        self.viewer.set_wipes_radius(radius);
    }
}
