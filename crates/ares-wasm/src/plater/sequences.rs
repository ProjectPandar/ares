//! A plate's filament sequences in its Plate Settings dialog (`Plater::open_platesettings_dialog`,
//! `Plater.cpp:23189-23260`), on `ares_core::PlaterSession`.

use ares_core::{LayerSequence, PlateSequences};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

/// One other-layers range, as JSON.
#[derive(Serialize, Deserialize)]
struct Range {
    begin: i32,
    end: i32,
    order: Vec<i32>,
}

/// A plate's sequences, as JSON; an empty list is Auto.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sequences {
    first_layer: Vec<i32>,
    other_layers: Vec<Range>,
}

#[wasm_bindgen]
impl PlaterSession {
    /// The 0-based plate `index`'s own first-layer order and other-layers ranges, as JSON.
    #[wasm_bindgen(js_name = plateFilamentSequences)]
    pub fn plate_filament_sequences(&self, index: usize) -> Result<String, JsValue> {
        let read = self
            .session
            .plate_filament_sequences(index)
            .map_err(js_error)?;
        let sequences = Sequences {
            first_layer: read.first_layer,
            other_layers: read
                .other_layers
                .into_iter()
                .map(|range| Range {
                    begin: range.begin,
                    end: range.end,
                    order: range.order,
                })
                .collect(),
        };
        Ok(serde_json::to_string(&sequences).expect("plate sequences serialize"))
    }

    /// The dialog's OK on the 0-based plate `index`, with the sequences as JSON. Returns whether
    /// they changed.
    #[wasm_bindgen(js_name = setPlateFilamentSequences)]
    pub fn set_plate_filament_sequences(
        &mut self,
        index: usize,
        sequences: &str,
    ) -> Result<bool, JsValue> {
        let sequences: Sequences = serde_json::from_str(sequences)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let sequences = PlateSequences {
            first_layer: sequences.first_layer,
            other_layers: sequences
                .other_layers
                .into_iter()
                .map(|range| LayerSequence {
                    begin: range.begin,
                    end: range.end,
                    order: range.order,
                })
                .collect(),
        };
        self.session
            .set_plate_filament_sequences(index, sequences)
            .map_err(js_error)
    }
}
