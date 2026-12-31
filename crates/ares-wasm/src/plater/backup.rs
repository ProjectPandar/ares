use ares_core::{BackupMember, BackupPatch, GuiProfileSliceRequest, ProfileSliceRequest};
use wasm_bindgen::prelude::*;

use super::{PlaterSession, PresetCatalog, ProfileSliceOptions, js_error};

fn patch_js(patch: BackupPatch) -> Result<JsValue, JsValue> {
    let out = js_sys::Object::new();
    let manifest = js_sys::Uint8Array::from(patch.manifest.as_slice());
    js_sys::Reflect::set(&out, &"manifest".into(), &manifest)?;
    let written = js_sys::Array::new();
    for BackupMember { name, bytes } in patch.written {
        let entry = js_sys::Object::new();
        js_sys::Reflect::set(&entry, &"name".into(), &JsValue::from_str(&name))?;
        js_sys::Reflect::set(
            &entry,
            &"bytes".into(),
            &js_sys::Uint8Array::from(bytes.as_slice()),
        )?;
        written.push(&entry);
    }
    js_sys::Reflect::set(&out, &"written".into(), &written)?;
    let removed = js_sys::Array::new();
    for name in patch.removed {
        removed.push(&JsValue::from_str(&name));
    }
    js_sys::Reflect::set(&out, &"removed".into(), &removed)?;
    Ok(out.into())
}

#[wasm_bindgen]
impl PlaterSession {
    #[wasm_bindgen(js_name = backup)]
    pub fn backup(&mut self, overrides_json: Option<String>) -> Result<JsValue, JsValue> {
        let overrides = crate::parse_overrides(overrides_json.as_deref()).map_err(js_error)?;
        let patch = self
            .session
            .backup_with_overrides(&overrides)
            .map_err(js_error)?;
        patch_js(patch)
    }

    #[wasm_bindgen(js_name = backupWithProfiles)]
    pub fn backup_with_profiles(
        &mut self,
        catalog: &PresetCatalog,
        selection_json: String,
        options_json: String,
    ) -> Result<JsValue, JsValue> {
        let options = ProfileSliceOptions::parse(&options_json).map_err(js_error)?;
        let overrides = options.overrides();
        let filename = self.filename.clone();
        let request = GuiProfileSliceRequest(ProfileSliceRequest {
            filename: &filename,
            catalog_json: catalog.catalog_json(),
            selection_json: &selection_json,
            plate: None,
            overrides: &overrides,
            placement: ares_core::Placement::None,
        });
        let patch = self.session.backup(request).map_err(js_error)?;
        patch_js(patch)
    }

    #[wasm_bindgen(js_name = forgetBackup)]
    pub fn forget_backup(&mut self) {
        self.session.forget_backup();
    }
}

#[wasm_bindgen(js_name = backupArchive)]
pub fn backup_archive(
    manifest: &[u8],
    names: js_sys::Array,
    members: js_sys::Array,
) -> Result<Vec<u8>, JsValue> {
    let mut parts = Vec::with_capacity(members.length() as usize);
    for index in 0..members.length() {
        let name = names
            .get(index)
            .as_string()
            .ok_or_else(|| JsValue::from_str("backup member name must be a string"))?;
        let bytes = js_sys::Uint8Array::new(&members.get(index)).to_vec();
        parts.push(BackupMember { name, bytes });
    }
    ares_core::backup_archive(manifest, &parts).map_err(js_error)
}
