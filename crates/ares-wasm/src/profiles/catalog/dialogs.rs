use ares_core::{
    ConfigOverrides, PresetInfo, PresetRef, TransferSwitch, TransferTarget, UnsavedAction,
    UnsavedLeave,
};
use serde::Deserialize;
use wasm_bindgen::prelude::*;

use super::PresetCatalog;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TransferRequest {
    name: String,
    #[serde(default)]
    selected: Option<Vec<String>>,
    #[serde(default)]
    switch: Option<String>,
    #[serde(default)]
    old_printer: Option<String>,
    #[serde(default)]
    new_printer: Option<String>,
}

#[derive(Deserialize)]
struct SaveInfo {
    #[serde(default)]
    system: bool,
    #[serde(default)]
    default: bool,
    #[serde(default)]
    from_bundle: bool,
}

#[wasm_bindgen]
impl PresetCatalog {
    #[wasm_bindgen(js_name = presetChangeRows)]
    pub fn preset_change_rows(
        &self,
        kind: &str,
        name: &str,
        edits: &str,
    ) -> Result<String, JsValue> {
        let edits = ConfigOverrides::from_json(edits.as_bytes())
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let rows =
            ares_core::preset_change_rows(self.catalog_json(), PresetRef { kind, name }, &edits)
                .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&rows).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = presetCompare)]
    pub fn preset_compare(
        &self,
        kind: &str,
        left: &str,
        right: &str,
        edited: Option<String>,
    ) -> Result<String, JsValue> {
        #[derive(Deserialize)]
        struct Edited {
            name: String,
            edits: ConfigOverrides,
        }
        let edited = match edited {
            Some(json) => Some(
                serde_json::from_str::<Edited>(&json)
                    .map_err(|error| JsValue::from_str(&error.to_string()))?,
            ),
            None => None,
        };
        let left = PresetRef { kind, name: left };
        let right = PresetRef { kind, name: right };
        let edit = edited.as_ref().map(|edit| ares_core::PresetCompareEdit {
            name: &edit.name,
            edits: &edit.edits,
        });
        let compare = ares_core::preset_compare(self.catalog_json(), left, right, edit)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&compare).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = presetTransferOptions)]
    pub fn preset_transfer_options(&self, kind: &str, request: &str) -> Result<String, JsValue> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Request {
            left: String,
            left_edits: String,
            right: String,
            right_edits: String,
            options: Vec<String>,
        }
        let request: Request =
            serde_json::from_str(request).map_err(|error| JsValue::from_str(&error.to_string()))?;
        let left_edits = ConfigOverrides::from_json(request.left_edits.as_bytes())
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let right_edits = ConfigOverrides::from_json(request.right_edits.as_bytes())
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let config = ares_core::preset_transfer_options(
            self.catalog_json(),
            ares_core::PresetTransferOptions {
                source: PresetRef {
                    kind,
                    name: &request.left,
                },
                source_overrides: &left_edits,
                destination: PresetRef {
                    kind,
                    name: &request.right,
                },
                destination_overrides: &right_edits,
                options: &request.options,
            },
        )
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&config).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = presetNames)]
    pub fn preset_names(&self, kind: &str) -> Result<String, JsValue> {
        let names = ares_core::preset_names(self.catalog_json(), kind)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&names).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = presetTransfer)]
    pub fn preset_transfer(
        &self,
        kind: &str,
        name: &str,
        edits: &str,
        target: &str,
    ) -> Result<String, JsValue> {
        let edits = ConfigOverrides::from_json(edits.as_bytes())
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let target: TransferRequest =
            serde_json::from_str(target).map_err(|error| JsValue::from_str(&error.to_string()))?;
        let switch = match target.switch.as_deref() {
            None | Some("own") => TransferSwitch::OwnPreset,
            Some("process") => TransferSwitch::FollowsProcess,
            Some("printer") => TransferSwitch::FollowsPrinter {
                old_printer: target.old_printer.as_deref().unwrap_or_default(),
                new_printer: target.new_printer.as_deref().unwrap_or_default(),
            },
            Some(other) => {
                return Err(JsValue::from_str(&format!(
                    "unknown transfer switch {other}"
                )));
            }
        };
        let transfer = ares_core::preset_transfer(
            self.catalog_json(),
            PresetRef { kind, name },
            &edits,
            TransferTarget {
                name: &target.name,
                selected: target.selected.as_deref(),
                switch,
            },
        )
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&transfer).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = presetSavedConfig)]
    pub fn preset_saved_config(
        &self,
        kind: &str,
        name: &str,
        edits: &str,
        selected: &str,
    ) -> Result<String, JsValue> {
        let edits = ConfigOverrides::from_json(edits.as_bytes())
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let selected: Vec<String> = serde_json::from_str(selected)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let config = ares_core::preset_saved_config(
            self.catalog_json(),
            PresetRef { kind, name },
            &edits,
            &selected,
        )
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&config).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = presetKeepConfig)]
    pub fn preset_keep_config(
        &self,
        kind: &str,
        name: &str,
        edits: &str,
        selected: &str,
    ) -> Result<String, JsValue> {
        let edits = ConfigOverrides::from_json(edits.as_bytes())
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let selected: Option<Vec<String>> = serde_json::from_str(selected)
            .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let config = ares_core::preset_keep_config(
            self.catalog_json(),
            PresetRef { kind, name },
            &edits,
            selected.as_deref(),
        )
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
        serde_json::to_string(&config).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = projectPresetPrompt)]
    pub fn project_preset_prompt(
        &self,
        leave: &str,
        project_saved: bool,
    ) -> Result<String, JsValue> {
        let leave: UnsavedLeave =
            serde_json::from_value(serde_json::Value::String(leave.to_owned()))
                .map_err(|error| JsValue::from_str(&error.to_string()))?;
        let prompt = ares_core::project_preset_prompt(leave, project_saved);
        serde_json::to_string(&prompt).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = rememberedPresetAction)]
    pub fn remembered_preset_action(
        &self,
        value: Option<i32>,
        actions: &str,
    ) -> Result<String, JsValue> {
        let actions: Vec<String> =
            serde_json::from_str(actions).map_err(|error| JsValue::from_str(&error.to_string()))?;
        let actions = actions
            .into_iter()
            .map(|action| match action.as_str() {
                "transfer" => Ok(UnsavedAction::Transfer),
                "discard" => Ok(UnsavedAction::Discard),
                "save" => Ok(UnsavedAction::Save),
                other => Err(JsValue::from_str(&format!(
                    "unknown unsaved action {other}"
                ))),
            })
            .collect::<Result<Vec<_>, _>>()?;
        let action = ares_core::remembered_preset_action(value.map(i64::from), &actions);
        serde_json::to_string(&action).map_err(|error| JsValue::from_str(&error.to_string()))
    }

    #[wasm_bindgen(js_name = saveNeedsNameDialog)]
    pub fn save_needs_name_dialog(&self, info: &str) -> Result<bool, JsValue> {
        let info: SaveInfo =
            serde_json::from_str(info).map_err(|error| JsValue::from_str(&error.to_string()))?;
        Ok(ares_core::save_needs_name_dialog(&PresetInfo {
            system: info.system,
            project_embedded: false,
            default: info.default,
            inherits: String::new(),
            alias: String::new(),
            from_bundle: info.from_bundle,
            base: String::new(),
        }))
    }

    #[wasm_bindgen(js_name = unsavedHeader)]
    pub fn unsaved_header(&self, name: &str, transfer: bool) -> String {
        ares_core::unsaved_header(name, transfer)
    }

    #[wasm_bindgen(js_name = presetSyncVariantRows)]
    pub fn preset_sync_variant_rows(&self, kind: &str, request: &str) -> Result<String, JsValue> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Request {
            name: String,
            edits: String,
            page_options: String,
            columns: String,
        }
        let request: Request =
            serde_json::from_str(request).map_err(|e| JsValue::from_str(&e.to_string()))?;
        let edits = ConfigOverrides::from_json(request.edits.as_bytes())
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let page_options: Vec<String> = serde_json::from_str(&request.page_options)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let page_options: Vec<&str> = page_options.iter().map(String::as_str).collect();
        let columns: ares_core::SyncColumns = serde_json::from_str(&request.columns)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let rows = ares_core::preset_sync_variant_rows(
            self.catalog_json(),
            PresetRef {
                kind,
                name: &request.name,
            },
            &edits,
            &page_options,
            &columns,
        )
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
        serde_json::to_string(&rows).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    #[wasm_bindgen(js_name = presetSyncVariantApply)]
    pub fn preset_sync_variant_apply(&self, kind: &str, request: &str) -> Result<String, JsValue> {
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Request {
            name: String,
            edits: String,
            columns: String,
            ticked: String,
        }
        let request: Request =
            serde_json::from_str(request).map_err(|e| JsValue::from_str(&e.to_string()))?;
        let edits = ConfigOverrides::from_json(request.edits.as_bytes())
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let columns: ares_core::SyncColumns = serde_json::from_str(&request.columns)
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        let ticked: Vec<(String, usize)> =
            serde_json::from_str(&request.ticked).map_err(|e| JsValue::from_str(&e.to_string()))?;
        let config = ares_core::preset_sync_variant_apply(
            self.catalog_json(),
            PresetRef {
                kind,
                name: &request.name,
            },
            &edits,
            &columns,
            &ticked,
        )
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
        serde_json::to_string(&config).map_err(|e| JsValue::from_str(&e.to_string()))
    }
}
