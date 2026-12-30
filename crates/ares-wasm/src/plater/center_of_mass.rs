//! Prepare-view center-of-mass markers as packed typed arrays
//! (`GLCanvas3D::CenterOfMass::model_markers`, `GLCanvas3D.cpp:1041-1158`).

use ares_core::Transform3d;
use ares_core::center_of_mass::{CenterOfMassMarker, CenterOfMassMarkers};
use wasm_bindgen::prelude::*;

use super::{PlaterSession, error::js_error};

const KIND_PLATE: u32 = 0;
const KIND_OBJECT: u32 = 1;
const KIND_SUPPORT: u32 = 2;
const KIND_BODY: u32 = 3;
const NONE: u32 = u32::MAX;

/// Packed Prepare markers:
/// - `headers` stride 5: `[kind (0 plate, 1 object, 2 support, 3 body),
///   assembly (0/1), object index or u32::MAX, instance index or u32::MAX,
///   plate index or u32::MAX]`
/// - `boxes` stride 6: box min/max xyz
/// - `box_flags` stride 1: box defined
/// - `sums` stride 11: mass, volume, moment xyz, second xyz, cross xyz
/// - `names`: object name (empty for plate and supports)
#[wasm_bindgen]
pub struct CenterOfMassPrepareData {
    markers: CenterOfMassMarkers,
    headers: Vec<u32>,
    boxes: Vec<f64>,
    box_flags: Vec<u8>,
    sums: Vec<f64>,
    names: Vec<String>,
}

fn optional(value: Option<usize>) -> u32 {
    value.map_or(NONE, |index| index as u32)
}

fn push_marker(buffers: &mut CenterOfMassPrepareData, kind: u32, marker: &CenterOfMassMarker) {
    buffers.headers.extend_from_slice(&[
        kind,
        u32::from(marker.assembly),
        optional(marker.object),
        optional(marker.instance),
        optional(marker.plate),
    ]);
    buffers.boxes.extend_from_slice(&marker.bounds.min);
    buffers.boxes.extend_from_slice(&marker.bounds.max);
    buffers.box_flags.push(u8::from(marker.bounds.defined));
    buffers.sums.push(marker.sum.mass);
    buffers.sums.push(marker.sum.volume);
    buffers.sums.extend_from_slice(&marker.sum.moment);
    buffers.sums.extend_from_slice(&marker.sum.second);
    buffers.sums.extend_from_slice(&marker.sum.cross);
    buffers.names.push(marker.name.clone());
}

impl CenterOfMassPrepareData {
    fn from_markers(markers: CenterOfMassMarkers) -> Self {
        let mut buffers = Self {
            markers: markers.clone(),
            headers: Vec::new(),
            boxes: Vec::new(),
            box_flags: Vec::new(),
            sums: Vec::new(),
            names: Vec::new(),
        };
        for marker in &markers.plates {
            push_marker(&mut buffers, KIND_PLATE, marker);
        }
        for marker in &markers.objects {
            push_marker(&mut buffers, KIND_OBJECT, marker);
        }
        for marker in &markers.supports {
            push_marker(&mut buffers, KIND_SUPPORT, marker);
        }
        for marker in &markers.bodies {
            push_marker(&mut buffers, KIND_BODY, marker);
        }
        buffers
    }
}

#[wasm_bindgen]
impl CenterOfMassPrepareData {
    /// Number of marker records.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.names.len()
    }

    /// Uint32Array stride 5: kind, assembly, object, instance, plate.
    #[wasm_bindgen(js_name = takeHeaders)]
    pub fn take_headers(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.headers)
    }

    /// Float64Array stride 6: box min/max xyz.
    #[wasm_bindgen(js_name = takeBoxes)]
    pub fn take_boxes(&mut self) -> Vec<f64> {
        std::mem::take(&mut self.boxes)
    }

    /// Uint8Array stride 1: box defined.
    #[wasm_bindgen(js_name = takeBoxFlags)]
    pub fn take_box_flags(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.box_flags)
    }

    /// Float64Array stride 11: mass, volume, moment xyz, second xyz, cross xyz.
    #[wasm_bindgen(js_name = takeSums)]
    pub fn take_sums(&mut self) -> Vec<f64> {
        std::mem::take(&mut self.sums)
    }

    /// Marker names, object names for object and body markers.
    #[wasm_bindgen(js_name = takeNames)]
    pub fn take_names(&mut self) -> Vec<String> {
        std::mem::take(&mut self.names)
    }

    /// The same markers with one instance's world delta (column-major 4x4)
    /// applied as `MassProperties::transformed` does.
    #[wasm_bindgen(js_name = transformedInstance)]
    pub fn transformed_instance(
        &self,
        object: u32,
        instance: u32,
        delta: Vec<f64>,
    ) -> Result<CenterOfMassPrepareData, JsValue> {
        let matrix: [f64; 16] = delta
            .try_into()
            .map_err(|_| js_error("the instance delta must have 16 numbers"))?;
        if matrix.iter().any(|value| !value.is_finite()) {
            return Err(js_error("the instance delta must be finite"));
        }
        let moved = self.markers.transformed_instance(
            object as usize,
            instance as usize,
            Transform3d::from_column_major(matrix),
        );
        Ok(Self::from_markers(moved))
    }
}

#[wasm_bindgen]
impl PlaterSession {
    /// Prepare-view center-of-mass markers of the session: its plate membership
    /// and the selected filament densities (500 slabs, no drag coarsening;
    /// the browser transforms a dragged instance's markers itself).
    #[wasm_bindgen(js_name = centerOfMassMarkers)]
    pub fn center_of_mass_markers(
        &mut self,
        densities: Vec<f64>,
    ) -> Result<CenterOfMassPrepareData, JsValue> {
        let markers = self
            .session
            .center_of_mass_markers(&densities, false)
            .map_err(js_error)?;
        Ok(CenterOfMassPrepareData::from_markers(markers))
    }
}
