use super::{PlaterSession, js_error};
use ares_core::{PaintBrushPress, PaintChannel, PaintSample, PaintStep, PaintTool, PaintedFacets};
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
    #[serde(default)]
    samples: Option<Vec<Sample>>,
    #[serde(default)]
    height: Option<f32>,
    #[serde(default)]
    slot: Option<u8>,
}

#[derive(Deserialize)]
struct Sample {
    volume: u32,
    triangle: usize,
    hit: [f32; 3],
}

#[derive(Clone, Copy, Deserialize)]
struct Previous {
    triangle: usize,
    hit: [f32; 3],
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Tool {
    Triangle,
    Fill,
    Circle,
    Sphere,
    SmartFill,
    HeightRange,
}

fn parse_channel(channel: &str) -> Result<PaintChannel, JsValue> {
    channel.parse::<PaintChannel>().map_err(js_error)
}

/// A model part's painted leaves by state (`PaintedFacets`).
#[wasm_bindgen]
pub struct PaintedFacetsData {
    volume: u32,
    timestamp: u64,
    counts: Vec<u32>,
    positions: Vec<f32>,
}

impl PaintedFacetsData {
    fn new(volume: u32, facets: PaintedFacets) -> Self {
        Self {
            volume,
            timestamp: facets.timestamp,
            counts: facets.counts,
            positions: facets.positions,
        }
    }
}

#[wasm_bindgen]
impl PaintedFacetsData {
    #[wasm_bindgen(getter)]
    pub fn volume(&self) -> u32 {
        self.volume
    }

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

/// The painted leaves of every part touched by one press/stroke.
#[wasm_bindgen]
pub struct PaintedSteps {
    steps: Vec<Option<PaintedFacetsData>>,
}

impl PaintedSteps {
    fn new(steps: Vec<PaintStep>) -> Self {
        Self {
            steps: steps
                .into_iter()
                .map(|step| Some(PaintedFacetsData::new(step.volume, step.facets)))
                .collect(),
        }
    }
}

#[wasm_bindgen]
impl PaintedSteps {
    pub fn len(&self) -> u32 {
        self.steps.len() as u32
    }

    #[wasm_bindgen(js_name = takeStep)]
    pub fn take_step(&mut self, index: usize) -> Result<PaintedFacetsData, JsValue> {
        self.steps
            .get_mut(index)
            .and_then(Option::take)
            .ok_or_else(|| js_error("Paint step index out of range"))
    }
}

fn brush_press(press: &Press, tool: PaintTool) -> Result<PaintBrushPress, JsValue> {
    let camera = press
        .camera
        .ok_or_else(|| js_error("Brush press requires camera"))?;
    Ok(PaintBrushPress {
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
        height: press.height.unwrap_or(0.2),
        overhang_threshold_deg: press.overhang_threshold_deg,
        up_direction: press.up_direction,
        state: press.state,
    })
}

fn press_samples(press: Press) -> Vec<PaintSample> {
    press
        .samples
        .unwrap_or_default()
        .into_iter()
        .map(|sample| PaintSample {
            volume: sample.volume,
            triangle: sample.triangle,
            hit: sample.hit,
        })
        .collect()
}

fn paint_texture(
    session: &mut ares_core::PlaterSession,
    object: u32,
    volume: u32,
    slot: u8,
    press: Press,
) -> Result<Vec<PaintStep>, JsValue> {
    match press.tool {
        Tool::Triangle | Tool::Fill => {
            let tool = if matches!(press.tool, Tool::Triangle) {
                PaintTool::Triangle
            } else {
                PaintTool::Fill
            };
            let facets = session
                .paint_texture_facets_angle(
                    (object, volume),
                    slot,
                    (press.triangle, press.hit),
                    (tool, press.state, press.smart_fill_angle),
                )
                .map_err(js_error)?;
            Ok(vec![PaintStep { volume, facets }])
        }
        Tool::HeightRange => Err(js_error(
            "Height Range is not available for texture displacement",
        )),
        Tool::Circle | Tool::Sphere | Tool::SmartFill => {
            let tool = match press.tool {
                Tool::Circle => PaintTool::Circle,
                Tool::Sphere => PaintTool::Sphere,
                _ => PaintTool::SmartFill,
            };
            let brush = brush_press(&press, tool)?;
            let samples = press_samples(press);
            if samples.is_empty() {
                let facets = session
                    .paint_texture_brush_facets((object, volume), slot, brush)
                    .map_err(js_error)?;
                return Ok(vec![PaintStep { volume, facets }]);
            }
            session
                .paint_texture_brush_stroke((object, brush.instance), slot, brush, &samples)
                .map_err(js_error)
        }
    }
}

fn paint_channel(
    session: &mut ares_core::PlaterSession,
    object: u32,
    volume: u32,
    channel: ares_core::PaintChannel,
    press: Press,
) -> Result<Vec<PaintStep>, JsValue> {
    match press.tool {
        Tool::Triangle | Tool::Fill => {
            let tool = if matches!(press.tool, Tool::Triangle) {
                PaintTool::Triangle
            } else {
                PaintTool::Fill
            };
            let facets = session
                .paint_facets_angle(
                    (object, volume),
                    channel,
                    (press.triangle, press.hit),
                    (tool, press.state, press.smart_fill_angle),
                )
                .map_err(js_error)?;
            Ok(vec![PaintStep { volume, facets }])
        }
        Tool::HeightRange => session
            .paint_height_range(
                (object, press.instance),
                channel,
                (volume, press.triangle, press.hit),
                (press.height.unwrap_or(0.2), press.state),
            )
            .map_err(js_error),
        Tool::Circle | Tool::Sphere | Tool::SmartFill => {
            let tool = match press.tool {
                Tool::Circle => PaintTool::Circle,
                Tool::Sphere => PaintTool::Sphere,
                _ => PaintTool::SmartFill,
            };
            let brush = brush_press(&press, tool)?;
            let samples = press_samples(press);
            if samples.is_empty() {
                let facets = session
                    .paint_brush_facets((object, volume), channel, brush)
                    .map_err(js_error)?;
                return Ok(vec![PaintStep { volume, facets }]);
            }
            session
                .paint_brush_stroke((object, brush.instance), channel, brush, &samples)
                .map_err(js_error)
        }
    }
}

#[wasm_bindgen]
impl PlaterSession {
    /// A painting press on model part `volume` of object `object` on `channel`
    /// (`color` | `support` | `seam` | `fuzzy` | `texture`), the press as JSON
    /// `{triangle, hit: [x, y, z], tool: "triangle" | "fill" | "circle" | "sphere" | "smartFill", state}`;
    /// state 0 erases. Brush tools also send `instance`, `camera`, `radius`, `smartFillAngle`, `overhangThresholdDeg`, optional `previous`.
    #[wasm_bindgen(js_name = paintFacets)]
    pub fn paint_facets(
        &mut self,
        object: u32,
        volume: u32,
        channel: &str,
        press: &str,
    ) -> Result<PaintedSteps, JsValue> {
        let press: Press = serde_json::from_str(press).map_err(js_error)?;
        let steps = if channel == "texture" {
            let slot = press
                .slot
                .ok_or_else(|| js_error("Texture painting requires a slot"))?;
            paint_texture(&mut self.session, object, volume, slot, press)?
        } else {
            let channel = parse_channel(channel)?;
            paint_channel(&mut self.session, object, volume, channel, press)?
        };
        Ok(PaintedSteps::new(steps))
    }

    /// Opens the painting tool for object `object` on `channel` (or `slot` for `texture`), loading its live selectors.
    #[wasm_bindgen(js_name = beginPaintTool)]
    pub fn begin_paint_tool(
        &mut self,
        object: u32,
        channel: &str,
        slot: Option<u8>,
    ) -> Result<(), JsValue> {
        if channel == "texture" {
            let slot = slot.ok_or_else(|| js_error("Texture painting requires a slot"))?;
            return self
                .session
                .begin_texture_paint(object, slot)
                .map_err(js_error);
        }
        let channel = parse_channel(channel)?;
        self.session
            .begin_paint_tool(object, channel)
            .map_err(js_error)
    }

    /// Stroke end on `object` (`GLGizmoPainterBase::update_model_object`): serialises every changed
    /// live selector into its painting as one edit; call on pointer up / drag release.
    #[wasm_bindgen(js_name = releasePaint)]
    pub fn release_paint(
        &mut self,
        object: u32,
        channel: &str,
        slot: Option<u8>,
    ) -> Result<(), JsValue> {
        if channel == "texture" {
            let slot = slot.ok_or_else(|| js_error("Texture painting requires a slot"))?;
            return self
                .session
                .release_texture_paint(object, slot)
                .map_err(js_error);
        }
        let channel = parse_channel(channel)?;
        self.session
            .release_paint(object, channel)
            .map_err(js_error)
    }

    /// Drops the live selectors of object `object` on `channel` (or `slot` for `texture`) when its painting tool closes.
    #[wasm_bindgen(js_name = closePaintTool)]
    pub fn close_paint_tool(
        &mut self,
        object: u32,
        channel: &str,
        slot: Option<u8>,
    ) -> Result<(), JsValue> {
        if channel == "texture" {
            let slot = slot.ok_or_else(|| js_error("Texture painting requires a slot"))?;
            self.session.close_texture_paint(object, slot);
            return Ok(());
        }
        let channel = parse_channel(channel)?;
        self.session.close_paint_tool(object, channel);
        Ok(())
    }

    /// Gap Fill Apply on object `object` for `channel` with `gap_area`.
    #[wasm_bindgen(js_name = gapFill)]
    pub fn gap_fill(&mut self, object: u32, channel: &str, gap_area: f32) -> Result<(), JsValue> {
        let channel = parse_channel(channel)?;
        self.session
            .gap_fill(object, channel, gap_area)
            .map_err(js_error)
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
        slot: Option<u8>,
    ) -> Result<PaintedFacetsData, JsValue> {
        let facets = if channel == "texture" {
            let slot = slot.ok_or_else(|| js_error("Texture painting requires a slot"))?;
            self.session
                .texture_painted_facets((object, volume), slot)
                .map_err(js_error)?
        } else {
            let channel = parse_channel(channel)?;
            self.session
                .painted_facets(object, volume, channel)
                .map_err(js_error)?
        };
        Ok(PaintedFacetsData::new(volume, facets))
    }
}
