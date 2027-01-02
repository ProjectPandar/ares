use serde_json::{Value, json};

#[test]
fn printer_page2_lists_match_upstream_sort() {
    let Some(bin) = super::probe_bin() else {
        return;
    };
    let root = crate::runner::repo_root().join("OrcaSlicer/resources/profiles");
    let (catalog, _, _) = super::compare::load_catalog(&root);
    let art = crate::artifacts::root_from_env().unwrap();
    let data = tempfile::Builder::new()
        .prefix("printer-page2-data-")
        .tempdir_in(art)
        .unwrap();
    std::os::unix::fs::symlink(&root, data.path().join("system")).unwrap();
    let resources = crate::runner::repo_root().join("OrcaSlicer/resources");
    let mut compared = 0usize;
    let mut diffs = Vec::new();
    for vendor in ["BBL", "Creality", "Snapmaker", "Anycubic", "Prusa"] {
        for nozzle in [0.2_f32, 0.4, 0.5, 0.6, 0.8, 2.0] {
            for selected in [None, Some(("Snapmaker J1", "Snapmaker J1 (0.4 nozzle)"))] {
                let probe = super::run_probe(
                    &bin,
                    &json!({
                        "command": "printer-page2", "data_dir": data.path(),
                        "resources_dir": resources, "user_dir": "default",
                        "vendor": vendor, "nozzle": nozzle,
                        "selected_printer": selected.map(|(model, _)| model).unwrap_or("")
                    }),
                );
                let diff = compare_page2_case(&catalog, vendor, selected, nozzle, &probe);
                compared += usize::from(diff.is_none());
                diffs.extend(diff);
            }
        }
    }
    eprintln!(
        "printer page2 lists compared {compared}; differences {}",
        diffs.len()
    );
    for line in diffs.iter().take(5) {
        eprintln!("DIFF {line}");
    }
    assert!(
        diffs.is_empty(),
        "first: {}",
        diffs.first().cloned().unwrap_or_default()
    );
}

fn compare_page2_case(
    catalog: &str,
    vendor: &str,
    selected: Option<(&str, &str)>,
    nozzle: f32,
    probe: &Value,
) -> Option<String> {
    if probe.get("error").is_some() {
        return Some(format!("{vendor} {nozzle} {selected:?}: probe {probe}"));
    }
    let expected: Vec<String> = probe["models"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let actual = ares_core::printer_page2_choices(
        catalog,
        Some(vendor),
        selected.map(|(_, preset)| preset),
        nozzle,
    )
    .unwrap();
    let actual: Vec<String> = actual.models.iter().map(|m| m.label.clone()).collect();
    if actual == expected {
        None
    } else {
        Some(format!(
            "{vendor} nozzle={nozzle} selected={selected:?}: ares={actual:?} original={expected:?}"
        ))
    }
}
