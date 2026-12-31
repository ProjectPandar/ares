//! Clipboard copy, cut, paste and group clone of the plater session
//! (`docs/architecture/web-plate-copy-paste.md`).

use ares_core::SliceError;
use ares_core::plater::Clipboard;
use wasm_bindgen::prelude::*;

use super::{PlaterSession, SettingsJson, js_error};

/// The selection clipboard (`Selection::m_clipboard`, `GUI/Selection.hpp:113-140`).
#[wasm_bindgen]
pub struct PlaterClipboard {
    clipboard: Clipboard,
}

#[wasm_bindgen]
impl PlaterClipboard {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            clipboard: Clipboard::default(),
        }
    }
}

impl Default for PlaterClipboard {
    fn default() -> Self {
        Self::new()
    }
}

pub(super) fn selection_pairs(selection: Vec<usize>) -> Result<Vec<(usize, usize)>, JsValue> {
    if !selection.len().is_multiple_of(2) {
        return Err(js_error(SliceError::InvalidInput(
            "selection must be (object, instance) pairs".to_owned(),
        )));
    }
    Ok(selection
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[object, instance]| (object, instance))
        .collect())
}

#[wasm_bindgen]
impl PlaterSession {
    /// Copy of the selected whole instances (`Plater::copy_selection_to_clipboard`).
    #[wasm_bindgen(js_name = copySelection)]
    pub fn copy_selection(
        &mut self,
        selection: Vec<usize>,
        clipboard: &mut PlaterClipboard,
    ) -> Result<(), JsValue> {
        let selection = selection_pairs(selection)?;
        self.session.clear_layer_range_clipboard();
        self.session
            .copy_objects(&selection, &mut clipboard.clipboard)
            .map_err(js_error)
    }

    /// Cut of the selected whole instances (`Plater::cut_selection_to_clipboard`).
    #[wasm_bindgen(js_name = cutSelection)]
    pub fn cut_selection(
        &mut self,
        selection: Vec<usize>,
        clipboard: &mut PlaterClipboard,
    ) -> Result<(), JsValue> {
        let selection = selection_pairs(selection)?;
        self.session.clear_layer_range_clipboard();
        self.session
            .cut_objects(&selection, &mut clipboard.clipboard)
            .map_err(js_error)
    }

    /// The Edit menu's "Delete Selected" (`Plater::remove_selected` -> `Selection::erase`).
    #[wasm_bindgen(js_name = deleteSelection)]
    pub fn delete_selection(&mut self, selection: Vec<usize>) -> Result<(), JsValue> {
        let selection = selection_pairs(selection)?;
        let mut triples = Vec::new();
        for (object, instance) in selection {
            let item = self
                .session
                .project()
                .objects()
                .get(object)
                .ok_or_else(|| {
                    js_error(SliceError::InvalidInput(format!(
                        "there is no object {object}"
                    )))
                })?;
            if instance >= item.instances().len() {
                return Err(js_error(SliceError::InvalidInput(format!(
                    "no instance {instance} of object {object}"
                ))));
            }
            for volume in 0..item.volumes().len() {
                triples.push((object, instance, volume));
            }
        }
        self.session
            .delete_selection(&triples)
            .map(|_| ())
            .map_err(js_error)
    }

    /// Paste from the clipboard (`Plater::paste_from_clipboard`).
    #[wasm_bindgen(js_name = pasteClipboard)]
    pub fn paste_clipboard(&mut self, clipboard: &PlaterClipboard) -> Result<(), JsValue> {
        self.session
            .paste_objects(&clipboard.clipboard)
            .map_err(js_error)
    }

    /// Clone the selection `count` times (`CloneDialog.cpp:85-125`), then optionally arrange
    /// the current plate with the settings in `settings_json`; `None` skips arranging.
    #[wasm_bindgen(js_name = cloneObjects)]
    pub fn clone_objects(
        &mut self,
        selection: Vec<usize>,
        count: u32,
        settings_json: Option<String>,
        clipboard: &mut PlaterClipboard,
    ) -> Result<(), JsValue> {
        let selection = selection_pairs(selection)?;
        let settings = settings_json
            .as_deref()
            .map(SettingsJson::parse)
            .transpose()?;
        self.session
            .clone_objects(&selection, count, settings, &mut clipboard.clipboard)
            .map_err(js_error)
    }
}
