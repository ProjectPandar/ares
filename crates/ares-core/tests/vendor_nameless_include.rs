use ares_core::{PresetCatalogHandle, ProfileKind, SliceError, VendorManifest};
use serde_json::{Value, json};

const ROW: &str = "Manifest Template";
const TEMPLATE: &str = "process/height.json";
const PROCESS: &str = "Vendor Print";

#[test]
fn incremental_vendor_catalog_binds_nameless_include() {
    check_templates(|vendor| {
        let mut catalog = PresetCatalogHandle::new();
        catalog.add_vendor(vendor.to_string().as_bytes())?;
        Ok(catalog)
    });
}

#[test]
fn one_shot_vendor_catalog_binds_nameless_include() {
    check_templates(|vendor| {
        PresetCatalogHandle::from_json(&json!({"vendors": [vendor], "imports": []}).to_string())
    });
}

#[test]
fn installed_resource_manifest_binds_nameless_include() {
    check_templates(|vendor| {
        let index = serde_json::to_vec(&vendor["index"]).unwrap();
        let manifest = VendorManifest::parse_optional("Example", &index)?.unwrap();
        let files: Vec<_> = vendor["files"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(path, child)| (path, serde_json::to_vec(child).unwrap()))
            .collect();
        let mut catalog = PresetCatalogHandle::new();
        catalog.add_vendor_manifest(
            manifest,
            files
                .iter()
                .map(|(path, bytes)| (path.as_str(), bytes.as_slice())),
        )?;
        Ok(catalog)
    });
}

fn check_templates(load: impl Fn(&Value) -> Result<PresetCatalogHandle, SliceError>) {
    let named = json!({"name": ROW, "instantiation": "false", "layer_height": "0.21"});
    for (template, includes, expected) in [
        (named.clone(), true, "0.21"),
        (named, false, "0.20"),
        (json!({"layer_height": "0.21"}), true, "0.21"),
        (
            json!({"name": "", "instantiation": "", "layer_height": "0.21"}),
            true,
            "0.21",
        ),
    ] {
        let catalog = load(&vendor(template.clone(), includes))
            .unwrap_or_else(|error| panic!("vendor template {template}: {error}"));
        let values = catalog
            .preset_values(
                ProfileKind::Process,
                &[PROCESS.to_owned()],
                &["layer_height"],
            )
            .unwrap();
        assert_eq!(
            serde_json::to_value(values).unwrap(),
            json!([{"layer_height": expected}])
        );
    }
    for metadata in [
        json!({"name": null}),
        json!({"instantiation": null}),
        json!({"instantiation": 1}),
        json!({"instantiation": "true"}),
        json!({"include": 1}),
    ] {
        assert!(
            matches!(
                load(&vendor(metadata.clone(), true)),
                Err(SliceError::InvalidInput(_))
            ),
            "invalid template {metadata} should still be rejected"
        );
    }
}

fn vendor(template: Value, includes: bool) -> Value {
    let mut process = json!({"name": PROCESS, "type": "process", "inherits": "Vendor Base"});
    if includes {
        process["include"] = json!([ROW]);
    }
    json!({
        "id": "Example",
        "index": {"name": "Example", "process_list": [
            {"name": "Vendor Base", "sub_path": "process/base.json"},
            {"name": ROW, "sub_path": TEMPLATE},
            {"name": PROCESS, "sub_path": "process/print.json"}
        ]},
        "files": {
            "process/base.json": {"name": "Vendor Base", "type": "process", "layer_height": "0.20"},
            (TEMPLATE): template,
            "process/print.json": process
        }
    })
}
