use ares_core::PresetCatalogHandle;
use serde_json::json;

use super::acme_vendor;

#[test]
fn vendor_load_rejects_an_instantiated_printer_without_a_variant() {
    let mut vendor = acme_vendor();
    vendor["index"]["machine_list"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name": "Acme Loose", "sub_path": "machine/loose.json"}));
    vendor["files"]["machine/loose.json"] = json!({
        "type": "machine", "name": "Acme Loose", "inherits": "fdm_acme_common",
        "from": "system", "instantiation": "true", "printer_model": "Acme A1"
    });
    // PresetBundle.cpp:7877-7883,8066-8071 rejects the row while loading the vendor.
    let mut catalog = PresetCatalogHandle::new();
    let error = catalog
        .add_vendor(&serde_json::to_vec(&vendor).unwrap())
        .unwrap_err();
    assert!(
        matches!(&error, ares_core::SliceError::InvalidPresetFile(reason)
        if reason.text() == "Acme Loose: can not find printer_variant"),
        "{error}"
    );
}
