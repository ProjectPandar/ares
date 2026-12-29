use ares_core::gcode_processor::{ObjectMass, ObjectMassSum};
use wasm_bindgen::prelude::*;

const HEADER_WORDS: usize = 4;
const BOX_VALUES: usize = 12;
const SUM_VALUES: usize = 11;

/// Center-of-mass viewer records as typed arrays:
/// - `headers` stride 4: `[kind (0 plate, 1 object, 2 body, 3 support),
///   assembly (0/1), model instance index (i32 bits), layer count]`
/// - `boxes` stride 12: box min/max xyz followed by belt-box min/max xyz
/// - `box_flags` stride 2: box defined, belt-box defined
/// - `sums` per layer stride 11: mass, volume, moment xyz, second xyz,
///   cross xyz; cumulative in layer order, records in header order
/// - `names`: model object names aligned with headers (empty for plate,
///   bodies and supports)
#[wasm_bindgen]
#[derive(Default)]
pub struct CenterOfMassBuffers {
    headers: Vec<u32>,
    boxes: Vec<f64>,
    box_flags: Vec<u8>,
    sums: Vec<f64>,
    names: Vec<String>,
}

fn push_mass(buffers: &mut CenterOfMassBuffers, kind: u32, mass: &ObjectMass) {
    buffers.headers.extend_from_slice(&[
        kind,
        u32::from(mass.assembly),
        mass.instance as u32,
        mass.printed_up_to_layer.len() as u32,
    ]);
    buffers.names.push(mass.name.clone());
    buffers.boxes.extend_from_slice(&mass.bounds.min);
    buffers.boxes.extend_from_slice(&mass.bounds.max);
    buffers.boxes.extend_from_slice(&mass.belt_bounds.min);
    buffers.boxes.extend_from_slice(&mass.belt_bounds.max);
    buffers.box_flags.extend_from_slice(&[
        u8::from(mass.bounds.defined),
        u8::from(mass.belt_bounds.defined),
    ]);
    for sum in &mass.printed_up_to_layer {
        push_sum(&mut buffers.sums, sum);
    }
}

fn push_sum(sums: &mut Vec<f64>, sum: &ObjectMassSum) {
    sums.push(sum.mass);
    sums.push(sum.volume);
    sums.extend_from_slice(&sum.moment);
    sums.extend_from_slice(&sum.second);
    sums.extend_from_slice(&sum.cross);
}

impl CenterOfMassBuffers {
    pub(crate) fn from_result(result: &ares_core::GCodeProcessorResult) -> Self {
        let mut plate = result.plate_mass.clone();
        let mut objects = result.object_masses.clone();
        let mut bodies = result.body_masses.clone();
        let mut supports = result.support_masses.clone();
        if let Some(transform) = result.belt_view_transform {
            plate.transform(transform);
            for mass in objects.iter_mut().chain(&mut bodies).chain(&mut supports) {
                mass.transform(transform);
            }
        }
        let mut buffers = Self::default();
        push_mass(&mut buffers, 0, &plate);
        for mass in &objects {
            push_mass(&mut buffers, 1, mass);
        }
        for mass in &bodies {
            push_mass(&mut buffers, 2, mass);
        }
        for mass in &supports {
            push_mass(&mut buffers, 3, mass);
        }
        debug_assert_eq!(buffers.headers.len() % HEADER_WORDS, 0);
        debug_assert_eq!(buffers.boxes.len(), buffers.names.len() * BOX_VALUES);
        debug_assert_eq!(buffers.box_flags.len(), buffers.names.len() * 2);
        debug_assert_eq!(buffers.sums.len() % SUM_VALUES, 0);
        buffers
    }
}

#[wasm_bindgen]
impl CenterOfMassBuffers {
    /// Number of mass records (plate, objects, bodies, supports).
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.names.len()
    }

    /// Uint32Array stride 4: kind, assembly, instance, layer count.
    #[wasm_bindgen(js_name = takeHeaders)]
    pub fn take_headers(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.headers)
    }

    /// Float64Array stride 12: box min/max xyz and belt-box min/max xyz.
    #[wasm_bindgen(js_name = takeBoxes)]
    pub fn take_boxes(&mut self) -> Vec<f64> {
        std::mem::take(&mut self.boxes)
    }

    /// Uint8Array stride 2: box defined, belt-box defined.
    #[wasm_bindgen(js_name = takeBoxFlags)]
    pub fn take_box_flags(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.box_flags)
    }

    /// Float64Array per-layer stride 11: mass, volume, moment xyz, second xyz, cross xyz.
    #[wasm_bindgen(js_name = takeSums)]
    pub fn take_sums(&mut self) -> Vec<f64> {
        std::mem::take(&mut self.sums)
    }

    /// Array of record names.
    #[wasm_bindgen(js_name = takeNames)]
    pub fn take_names(&mut self) -> Vec<String> {
        std::mem::take(&mut self.names)
    }
}
