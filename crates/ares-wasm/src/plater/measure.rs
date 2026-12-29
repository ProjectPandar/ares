//! Measure tool bindings (`GLGizmoMeasure` / `Measure::Measuring` session state).

use ares_core::measure::Vec3;
use ares_core::plater::SelectionScaleMode;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

fn target(values: &[u32]) -> Result<(usize, usize, usize), JsValue> {
    match values {
        &[object, instance, volume] => Ok((object as usize, instance as usize, volume as usize)),
        _ => Err(js_error("expected [object, instance, volume]")),
    }
}

fn parse_selection_mode(value: &str) -> Result<SelectionScaleMode, JsValue> {
    match value {
        "instance" => Ok(SelectionScaleMode::Instance),
        "volume" => Ok(SelectionScaleMode::Volume),
        _ => Err(js_error("expected selection mode instance or volume")),
    }
}

fn point(values: &[f64]) -> Result<Vec3, JsValue> {
    match values {
        &[x, y, z] => Ok(Vec3::new(x, y, z)),
        _ => Err(js_error("expected [x, y, z]")),
    }
}

#[wasm_bindgen]
impl PlaterSession {
    #[wasm_bindgen(js_name = measureOpen)]
    pub fn measure_open(
        &mut self,
        selected: Vec<u32>,
        use_inches: bool,
        selection_mode: &str,
    ) -> Result<String, JsValue> {
        self.session
            .measure_open(&selected, use_inches, parse_selection_mode(selection_mode)?)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = measureSetSelection)]
    pub fn measure_set_selection(
        &mut self,
        selected: Vec<u32>,
        selection_mode: &str,
    ) -> Result<String, JsValue> {
        self.session
            .measure_set_selection(&selected, parse_selection_mode(selection_mode)?)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = measureClose)]
    pub fn measure_close(&mut self) {
        self.session.measure_close();
    }

    #[wasm_bindgen(js_name = measureState)]
    pub fn measure_state(&mut self) -> String {
        self.session.measure_state()
    }

    #[wasm_bindgen(js_name = measureSetInches)]
    pub fn measure_set_inches(&mut self, use_inches: bool) -> String {
        self.session.measure_set_inches(use_inches)
    }

    #[wasm_bindgen(js_name = measurePick)]
    pub fn measure_pick(
        &mut self,
        target_values: Vec<u32>,
        face: usize,
        point_values: Vec<f64>,
        point_selection: bool,
    ) -> Result<String, JsValue> {
        self.session
            .measure_pick(
                target(&target_values)?,
                face,
                point(&point_values)?,
                point_selection,
            )
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = measureHover)]
    pub fn measure_hover(
        &mut self,
        target_values: Vec<u32>,
        face: usize,
        point_values: Vec<f64>,
    ) -> Result<String, JsValue> {
        self.session
            .measure_hover(target(&target_values)?, face, point(&point_values)?)
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = measurePickCenter)]
    pub fn measure_pick_center(&mut self, slot: usize) -> String {
        self.session.measure_pick_center(slot)
    }

    #[wasm_bindgen(js_name = measureScale)]
    pub fn measure_scale(&mut self, ratio: f64) -> Result<(), JsValue> {
        self.session
            .measure_scale(ratio)
            .map(|_| ())
            .map_err(js_error)
    }

    #[wasm_bindgen(js_name = measureReset)]
    pub fn measure_reset(&mut self, which: usize) -> String {
        self.session.measure_reset(which)
    }

    #[wasm_bindgen(js_name = measureEscape)]
    pub fn measure_escape(&mut self) -> String {
        self.session.measure_escape()
    }
}
