use super::{PlaterSession, js_error};
use ares_core::PaintTool;
use serde::Deserialize;
use wasm_bindgen::prelude::*;

/// One Color Painting press: mesh triangle `triangle` of the part at `hit` in its mesh coordinates.
#[derive(Deserialize)]
struct Press {
    triangle: usize,
    hit: [f32; 3],
    tool: Tool,
    state: u8,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Tool {
    Triangle,
    Fill,
}

/// A model part's painted leaves by state (`PaintedFacets`).
#[wasm_bindgen]
pub struct PaintedFacetsData {
    timestamp: u64,
    counts: Vec<u32>,
    positions: Vec<f32>,
}

#[wasm_bindgen]
impl PaintedFacetsData {
    #[wasm_bindgen(getter)]
    pub fn timestamp(&self) -> f64 {
        self.timestamp as f64
    }

    /// The leaf count of each state 0 to 16.
    #[wasm_bindgen(js_name = takeCounts)]
    pub fn take_counts(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.counts)
    }

    /// Three xyz corners per leaf in the part's mesh coordinates, by state.
    #[wasm_bindgen(js_name = takePositions)]
    pub fn take_positions(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.positions)
    }
}

#[wasm_bindgen]
impl PlaterSession {
    /// A Color Painting press on model part `volume` of object `object`, the press as JSON
    /// `{triangle, hit: [x, y, z], tool: "triangle" | "fill", state}`; state 0 erases.
    #[wasm_bindgen(js_name = paintFacets)]
    pub fn paint_facets(&mut self, object: u32, volume: u32, press: &str) -> Result<(), JsValue> {
        let press: Press = serde_json::from_str(press).map_err(js_error)?;
        let tool = match press.tool {
            Tool::Triangle => PaintTool::Triangle,
            Tool::Fill => PaintTool::Fill,
        };
        self.session
            .paint_facets(
                (object, volume),
                (press.triangle, press.hit),
                (tool, press.state),
            )
            .map_err(js_error)
    }

    /// Color Painting's "Erase all" on object `object`.
    #[wasm_bindgen(js_name = erasePaint)]
    pub fn erase_paint(&mut self, object: u32) {
        self.session.erase_paint(object);
    }

    #[wasm_bindgen(js_name = paintedFacets)]
    pub fn painted_facets(&self, object: u32, volume: u32) -> Result<PaintedFacetsData, JsValue> {
        let facets = self
            .session
            .painted_facets(object, volume)
            .map_err(js_error)?;
        Ok(PaintedFacetsData {
            timestamp: facets.timestamp,
            counts: facets.counts.to_vec(),
            positions: facets.positions,
        })
    }
}
