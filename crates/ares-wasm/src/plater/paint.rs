use super::{PlaterSession, js_error};
use ares_core::{PaintBrushPress, PaintChannel, PaintTool};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

/// One painting press: mesh triangle `triangle` of the part at `hit` in its mesh coordinates.
#[derive(Deserialize)]
struct Press {
    triangle: usize,
    hit: [f32; 3],
    tool: Tool,
    state: u8,
    #[serde(default)]
    instance: usize,
    #[serde(default)]
    previous: Option<Previous>,
    #[serde(default)]
    camera: Option<[f32; 3]>,
    #[serde(default)]
    radius: Option<f32>,
    #[serde(default, rename = "smartFillAngle")]
    smart_fill_angle: Option<f32>,
    #[serde(default, rename = "overhangThresholdDeg")]
    overhang_threshold_deg: Option<f32>,
    #[serde(default, rename = "upDirection")]
    up_direction: Option<[f32; 3]>,
}

#[derive(Deserialize)]
struct Previous {
    triangle: usize,
    hit: [f32; 3],
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Tool {
    Triangle,
    Fill,
    Circle,
    Sphere,
    SmartFill,
}

fn parse_channel(channel: &str) -> Result<PaintChannel, JsValue> {
    channel.parse::<PaintChannel>().map_err(js_error)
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

    /// The leaf count of each state 0 to the channel's maximum (Color: 0..=32).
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
    /// A painting press on model part `volume` of object `object` on `channel`
    /// (`color` | `support` | `seam` | `fuzzy`), the press as JSON
    /// `{triangle, hit: [x, y, z], tool: "triangle" | "fill" | "circle" | "sphere" | "smartFill", state}`;
    /// state 0 erases. Brush tools also send `instance`, `camera`, `radius`, `smartFillAngle`, `overhangThresholdDeg`, optional `previous`.
    #[wasm_bindgen(js_name = paintFacets)]
    pub fn paint_facets(
        &mut self,
        object: u32,
        volume: u32,
        channel: &str,
        press: &str,
    ) -> Result<(), JsValue> {
        let channel = parse_channel(channel)?;
        let press: Press = serde_json::from_str(press).map_err(js_error)?;
        match press.tool {
            Tool::Triangle | Tool::Fill => {
                let tool = if matches!(press.tool, Tool::Triangle) {
                    PaintTool::Triangle
                } else {
                    PaintTool::Fill
                };
                self.session
                    .paint_facets(
                        (object, volume),
                        channel,
                        (press.triangle, press.hit),
                        (tool, press.state),
                    )
                    .map_err(js_error)
            }
            Tool::Circle | Tool::Sphere | Tool::SmartFill => {
                let tool = match press.tool {
                    Tool::Circle => PaintTool::Circle,
                    Tool::Sphere => PaintTool::Sphere,
                    _ => PaintTool::SmartFill,
                };
                let camera = press
                    .camera
                    .ok_or_else(|| js_error("Brush press requires camera"))?;
                let brush = PaintBrushPress {
                    instance: press.instance,
                    triangle: press.triangle,
                    hit: press.hit,
                    previous: press
                        .previous
                        .map(|previous| (previous.triangle, previous.hit)),
                    camera,
                    tool,
                    radius: press.radius.unwrap_or(1.0),
                    smart_fill_angle: press.smart_fill_angle.unwrap_or(30.0),
                    overhang_threshold_deg: press.overhang_threshold_deg,
                    up_direction: press.up_direction,
                    state: press.state,
                };
                self.session
                    .paint_brush_facets((object, volume), channel, brush)
                    .map_err(js_error)
            }
        }
    }

    /// "Erase all" on object `object` for `channel`.
    #[wasm_bindgen(js_name = erasePaint)]
    pub fn erase_paint(&mut self, object: u32, channel: &str) -> Result<(), JsValue> {
        let channel = parse_channel(channel)?;
        self.session.erase_paint(object, channel);
        Ok(())
    }

    #[wasm_bindgen(js_name = paintedFacets)]
    pub fn painted_facets(
        &self,
        object: u32,
        volume: u32,
        channel: &str,
    ) -> Result<PaintedFacetsData, JsValue> {
        let channel = parse_channel(channel)?;
        let facets = self
            .session
            .painted_facets(object, volume, channel)
            .map_err(js_error)?;
        Ok(PaintedFacetsData {
            timestamp: facets.timestamp,
            counts: facets.counts,
            positions: facets.positions,
        })
    }
}
