use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[wasm_bindgen]
impl PlaterSession {
    /// Whole-session section caps: first float is the world plane offset, then all cap triangles.
    #[wasm_bindgen(js_name = sectionCaps)]
    pub fn section_caps(
        &mut self,
        normal: Vec<f64>,
        ratio: f64,
        toolpath_box: Option<Vec<f64>>,
    ) -> Result<Vec<f32>, JsValue> {
        let [nx, ny, nz] = match normal.as_slice() {
            [x, y, z] => [*x, *y, *z],
            _ => return Err(js_error("expected [nx, ny, nz]")),
        };
        let box3 = match toolpath_box.as_deref() {
            None => None,
            Some([x0, y0, z0, x1, y1, z1]) => Some([[*x0, *y0, *z0], [*x1, *y1, *z1]]),
            Some(_) => return Err(js_error("expected six toolpath box numbers")),
        };
        self.session
            .section_caps([nx, ny, nz], ratio, box3)
            .map_err(js_error)
    }

    /// Open cut plane section: fill length, fill triangles, then contour ring triangles.
    #[wasm_bindgen(js_name = cutSection)]
    pub fn cut_section(&mut self, fill: bool, from_below: bool) -> Result<Vec<f32>, JsValue> {
        let section = self
            .session
            .cut_section(fill, from_below)
            .map_err(js_error)?;
        let mut out = Vec::with_capacity(1 + section.fill.len() + section.contour.len());
        out.push(section.fill.len() as f32);
        out.extend_from_slice(&section.fill);
        out.extend_from_slice(&section.contour);
        Ok(out)
    }
}
