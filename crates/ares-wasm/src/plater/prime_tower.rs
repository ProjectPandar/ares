use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[wasm_bindgen]
impl PlaterSession {
    /// Prime tower previews of every plate (`PlaterSession::prime_tower_previews`), as JSON.
    #[wasm_bindgen(js_name = primeTowerPreviews)]
    pub fn prime_tower_previews(&self) -> Result<String, JsValue> {
        prime_tower_json(self.session.prime_tower_previews())
    }

    /// Where the plate's tower stops when it is dragged to `position`; `bounds` is
    /// `[min x, min y, max x, max y]` of its preview.
    #[wasm_bindgen(js_name = clampPrimeTower)]
    pub fn clamp_prime_tower(
        &self,
        plate: usize,
        bounds: &[f64],
        position: &[f64],
    ) -> Result<Vec<f64>, JsValue> {
        let (bounds, position) = tower_drag(bounds, position)?;
        Ok(self
            .session
            .clamp_prime_tower(plate, bounds, position)
            .to_vec())
    }

    #[wasm_bindgen(js_name = movePrimeTower)]
    pub fn move_prime_tower(
        &mut self,
        plate: usize,
        bounds: &[f64],
        position: &[f64],
    ) -> Result<(), JsValue> {
        let (bounds, position) = tower_drag(bounds, position)?;
        self.session.move_prime_tower(plate, bounds, position);
        Ok(())
    }

    #[wasm_bindgen(js_name = primeTowerPreviewsWithOverrides)]
    pub fn prime_tower_previews_with_overrides(
        &self,
        overrides_json: &str,
    ) -> Result<String, JsValue> {
        let overrides = crate::parse_overrides(Some(overrides_json)).map_err(js_error)?;
        prime_tower_json(self.session.prime_tower_previews_with_overrides(&overrides))
    }
}

fn prime_tower_json(
    previews: Result<Vec<ares_core::PrimeTowerPreview>, ares_core::SliceError>,
) -> Result<String, JsValue> {
    let previews = previews.map_err(js_error)?;
    serde_json::to_string(&previews).map_err(|error| JsValue::from_str(&error.to_string()))
}

type TowerDrag = ([[f64; 2]; 2], [f64; 2]);

fn tower_drag(bounds: &[f64], position: &[f64]) -> Result<TowerDrag, JsValue> {
    let (&[left, front, right, back], &[x, y]) = (bounds, position) else {
        return Err(JsValue::from_str(
            "a prime tower needs four bounds and a position",
        ));
    };
    Ok(([[left, front], [right, back]], [x, y]))
}
