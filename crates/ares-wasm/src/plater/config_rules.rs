use wasm_bindgen::prelude::*;

use super::{PlaterSession, js_error};

#[wasm_bindgen]
impl PlaterSession {
    /// Project-derived process rule facts: model filament types, plater filament values,
    /// variable layer height and filament facts.
    #[wasm_bindgen(js_name = configRuleProjectFacts)]
    pub fn config_rule_project_facts(
        &self,
        process_config_json: &str,
        filament_facts_json: &str,
    ) -> Result<String, JsValue> {
        let facts = self
            .session
            .config_rule_project_facts(process_config_json, filament_facts_json)
            .map_err(js_error)?;
        serde_json::to_string(&facts).map_err(|error| JsValue::from_str(&error.to_string()))
    }
    /// Scene-derived rule facts: used filament ids, variable layer presence and project slot facts.
    #[wasm_bindgen(js_name = configRuleSceneFacts)]
    pub fn config_rule_scene_facts(&self) -> Result<String, JsValue> {
        let facts = self.session.config_rule_scene_facts().map_err(js_error)?;
        serde_json::to_string(&facts).map_err(|error| JsValue::from_str(&error.to_string()))
    }
}
