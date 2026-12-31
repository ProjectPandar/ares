use ares_core::SliceError;
use ares_vgcode::{GCodeExtrusionRole, GCodeInputData, MoveType, PathVertex};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::*;

const VERTEX_WORDS: usize = 19;
const VERTEX_CHUNK: usize = 4096;

pub(crate) enum VertexWords {
    Owned(Vec<u32>),
    Js(js_sys::Uint32Array),
}

/// The preview input of one sliced plate, in transferable flat buffers.
pub struct PreviewHandOver {
    pub(crate) vertices: VertexWords,
    pub(crate) tool_colors: Vec<u8>,
    pub(crate) color_print_colors: Vec<u8>,
    pub(crate) spiral_vase_mode: bool,
}

/// One plate's preview input and window slice snapshot, as taken from a helper engine.
pub struct SliceHandOver {
    pub(crate) preview: PreviewHandOver,
    pub(crate) snapshot: Vec<u8>,
}

fn invalid(message: impl Into<String>) -> SliceError {
    SliceError::InvalidInput(format!("slice hand-over: {}", message.into()))
}

fn palette_bytes(palette: &[[u8; 4]]) -> Vec<u8> {
    palette.iter().flatten().copied().collect()
}

fn palette_from_bytes(bytes: &[u8]) -> Result<Vec<[u8; 4]>, SliceError> {
    if !bytes.len().is_multiple_of(4) {
        return Err(invalid("colour palette length is not a multiple of four"));
    }
    Ok(bytes.as_chunks::<4>().0.to_vec())
}

impl PreviewHandOver {
    pub(crate) fn from_input(input: &GCodeInputData) -> Self {
        let mut vertices = Vec::with_capacity(input.vertices.len() * VERTEX_WORDS);
        for vertex in &input.vertices {
            encode_vertex(vertex, &mut vertices);
        }
        Self {
            vertices: VertexWords::Owned(vertices),
            tool_colors: palette_bytes(&input.tools_colors),
            color_print_colors: palette_bytes(&input.color_print_colors),
            spiral_vase_mode: input.spiral_vase_mode,
        }
    }

    pub(crate) fn decode(&self) -> Result<GCodeInputData, SliceError> {
        let vertices = match &self.vertices {
            VertexWords::Owned(values) => decode_vertices(values.len(), |offset, out| {
                out.copy_from_slice(&values[offset..offset + out.len()]);
            })?,
            VertexWords::Js(array) => decode_vertices(array.length() as usize, |offset, out| {
                array
                    .subarray(offset as u32, (offset + out.len()) as u32)
                    .copy_to(out);
            })?,
        };
        Ok(GCodeInputData {
            spiral_vase_mode: self.spiral_vase_mode,
            vertices,
            tools_colors: palette_from_bytes(&self.tool_colors)?,
            color_print_colors: palette_from_bytes(&self.color_print_colors)?,
        })
    }
}

fn decode_vertices(
    word_count: usize,
    mut read_words: impl FnMut(usize, &mut [u32]),
) -> Result<Vec<PathVertex>, SliceError> {
    if !word_count.is_multiple_of(VERTEX_WORDS) {
        return Err(invalid("vertex array length is not a multiple of 19"));
    }
    let count = word_count / VERTEX_WORDS;
    let mut vertices = Vec::with_capacity(count);
    let mut buffer = vec![0u32; VERTEX_CHUNK * VERTEX_WORDS];
    let mut done = 0usize;
    while done < count {
        let take = (count - done).min(VERTEX_CHUNK);
        let words = &mut buffer[..take * VERTEX_WORDS];
        read_words(done * VERTEX_WORDS, words);
        for chunk in words.as_chunks::<VERTEX_WORDS>().0 {
            vertices.push(decode_vertex(chunk)?);
        }
        done += take;
    }
    Ok(vertices)
}

fn encode_vertex(v: &PathVertex, out: &mut Vec<u32>) {
    out.extend([
        v.position[0].to_bits(),
        v.position[1].to_bits(),
        v.position[2].to_bits(),
        v.height.to_bits(),
        v.width.to_bits(),
        v.feedrate.to_bits(),
        v.actual_feedrate.to_bits(),
        v.mm3_per_mm.to_bits(),
        v.fan_speed.to_bits(),
        v.temperature.to_bits(),
        v.times[0].to_bits(),
        v.times[1].to_bits(),
        v.layer_duration.to_bits(),
        v.pressure_advance.to_bits(),
        v.acceleration.to_bits(),
        v.jerk.to_bits(),
        v.gcode_id,
        v.layer_id,
        u32::from(v.role.index() as u8)
            | (u32::from(v.move_type.index() as u8) << 8)
            | (u32::from(v.extruder_id) << 16)
            | (u32::from(v.color_id) << 24),
    ]);
}

fn f32_word(word: u32) -> f32 {
    f32::from_bits(word)
}

fn decode_vertex(words: &[u32]) -> Result<PathVertex, SliceError> {
    let tags = words[18];
    let role_id = (tags & 0xff) as usize;
    let move_type_id = ((tags >> 8) & 0xff) as u8;
    let role = GCodeExtrusionRole::ALL
        .get(role_id)
        .copied()
        .ok_or_else(|| invalid("unknown extrusion role"))?;
    let move_type = move_type_from_index(move_type_id)?;
    Ok(PathVertex {
        position: [f32_word(words[0]), f32_word(words[1]), f32_word(words[2])],
        height: f32_word(words[3]),
        width: f32_word(words[4]),
        feedrate: f32_word(words[5]),
        actual_feedrate: f32_word(words[6]),
        mm3_per_mm: f32_word(words[7]),
        fan_speed: f32_word(words[8]),
        temperature: f32_word(words[9]),
        times: [f32_word(words[10]), f32_word(words[11])],
        layer_duration: f32_word(words[12]),
        pressure_advance: f32_word(words[13]),
        acceleration: f32_word(words[14]),
        jerk: f32_word(words[15]),
        gcode_id: words[16],
        layer_id: words[17],
        role,
        move_type,
        extruder_id: ((tags >> 16) & 0xff) as u8,
        color_id: ((tags >> 24) & 0xff) as u8,
    })
}

fn move_type_from_index(id: u8) -> Result<MoveType, SliceError> {
    match id {
        0 => Ok(MoveType::Noop),
        1 => Ok(MoveType::Retract),
        2 => Ok(MoveType::Unretract),
        3 => Ok(MoveType::Seam),
        4 => Ok(MoveType::ToolChange),
        5 => Ok(MoveType::ColorChange),
        6 => Ok(MoveType::PausePrint),
        7 => Ok(MoveType::CustomGCode),
        8 => Ok(MoveType::Travel),
        9 => Ok(MoveType::Wipe),
        10 => Ok(MoveType::Extrude),
        _ => Err(invalid("unknown move type")),
    }
}

fn set(object: &js_sys::Object, key: &str, value: &JsValue) -> Result<(), JsValue> {
    js_sys::Reflect::set(object, &JsValue::from_str(key), value).map(|_| ())
}

fn field(value: &JsValue, key: &str) -> Result<JsValue, JsValue> {
    js_sys::Reflect::get(value, &JsValue::from_str(key))
        .map_err(|_| JsValue::from_str(&format!("slice hand-over is missing {key}")))
}

fn bad(message: &str) -> JsValue {
    JsValue::from_str(message)
}

impl SliceHandOver {
    pub(crate) fn to_js(&self) -> Result<JsValue, JsValue> {
        let object = js_sys::Object::new();
        let vertices = match &self.preview.vertices {
            VertexWords::Owned(values) => js_sys::Uint32Array::from(values.as_slice()),
            VertexWords::Js(array) => array.subarray(0, array.length()),
        };
        let tool_colors = js_sys::Uint8Array::from(self.preview.tool_colors.as_slice());
        let color_print_colors =
            js_sys::Uint8Array::from(self.preview.color_print_colors.as_slice());
        let snapshot = js_sys::Uint8Array::from(self.snapshot.as_slice());
        set(&object, "vertices", vertices.as_ref())?;
        set(&object, "toolColors", tool_colors.as_ref())?;
        set(&object, "colorPrintColors", color_print_colors.as_ref())?;
        set(
            &object,
            "spiralVaseMode",
            &JsValue::from_bool(self.preview.spiral_vase_mode),
        )?;
        set(&object, "snapshot", snapshot.as_ref())?;
        Ok(object.into())
    }

    pub(crate) fn from_js(handover: &JsValue) -> Result<Self, JsValue> {
        let vertices = field(handover, "vertices")?
            .dyn_into::<js_sys::Uint32Array>()
            .map_err(|_| bad("slice hand-over vertices must be a Uint32Array"))?;
        let tool_colors = field(handover, "toolColors")?
            .dyn_into::<js_sys::Uint8Array>()
            .map_err(|_| bad("slice hand-over toolColors must be a Uint8Array"))?
            .to_vec();
        let color_print_colors = field(handover, "colorPrintColors")?
            .dyn_into::<js_sys::Uint8Array>()
            .map_err(|_| bad("slice hand-over colorPrintColors must be a Uint8Array"))?
            .to_vec();
        let spiral_vase_mode = field(handover, "spiralVaseMode")?
            .as_bool()
            .ok_or_else(|| bad("slice hand-over spiralVaseMode must be a boolean"))?;
        let snapshot = field(handover, "snapshot")?
            .dyn_into::<js_sys::Uint8Array>()
            .map_err(|_| bad("slice hand-over snapshot must be a Uint8Array"))?
            .to_vec();
        Ok(Self {
            preview: PreviewHandOver {
                vertices: VertexWords::Js(vertices),
                tool_colors,
                color_print_colors,
                spiral_vase_mode,
            },
            snapshot,
        })
    }
}
