use serde_json::json;

use super::vendor_preset_fixture::{
    FILAMENT, MACHINE, compare_vendor_admission, read_json, write_json,
};

const PROCESS: &str = "process/0.20mm Standard @Creality Ender3 0.4.json";
const CHILD: &str = "Ares Unselected Inheritance Witness";

#[derive(Clone, Copy)]
enum Parent {
    Earlier,
    Later,
    Absent,
}

#[test]
fn stock() {
    compare_vendor_admission("vendor-inherits-order-stock", true, |dir| {
        dir.join("system/Creality").join(FILAMENT)
    });
}

#[test]
fn earlier_machine() {
    compare("machine", MACHINE, Parent::Earlier, true);
}

#[test]
fn later_machine() {
    compare("machine", MACHINE, Parent::Later, true);
}

#[test]
fn earlier_process() {
    compare("process", PROCESS, Parent::Earlier, true);
}

#[test]
fn later_process() {
    compare("process", PROCESS, Parent::Later, true);
}

#[test]
fn earlier_filament() {
    compare("filament", FILAMENT, Parent::Earlier, true);
}

#[test]
fn later_filament() {
    compare("filament", FILAMENT, Parent::Later, true);
}

#[test]
fn absent_process() {
    compare("process", PROCESS, Parent::Absent, true);
}

#[test]
fn absent_config_only_process() {
    compare("process", PROCESS, Parent::Absent, false);
}

fn compare(kind: &str, anchor: &str, parent: Parent, instantiated: bool) {
    let order = match parent {
        Parent::Earlier => "earlier",
        Parent::Later => "later",
        Parent::Absent if instantiated => "absent",
        Parent::Absent => "absent-config-only",
    };
    compare_vendor_admission(
        &format!("vendor-inherits-order-{kind}-{order}"),
        matches!(parent, Parent::Earlier),
        |dir| {
            let system = dir.join("system");
            let vendor = system.join("Creality");
            let source = read_json(&vendor.join(anchor));
            let anchor_name = source["name"].as_str().unwrap();
            let inherits = match parent {
                Parent::Earlier | Parent::Later => anchor_name,
                Parent::Absent => "Ares Absent Parent",
            };
            let sub_path = format!("{kind}/ares-unselected-inheritance.json");
            let mut child = json!({
                "type": kind,
                "name": CHILD,
                "from": "system",
                "version": "2.5.0.0",
                "instantiation": if instantiated { "true" } else { "false" },
                "inherits": inherits,
            });
            // Independent of the printer and filament-ID admission checks.
            let fields: &[&str] = match kind {
                "machine" => &["printer_model", "printer_variant"],
                "filament" => &["filament_id"],
                "process" => &[],
                _ => unreachable!(),
            };
            for &field in fields {
                assert!(source[field].as_str().is_some_and(|s| !s.is_empty()));
                child[field] = source[field].clone();
            }
            write_json(&vendor.join(&sub_path), &child);

            let path = system.join("Creality.json");
            let mut manifest = read_json(&path);
            let rows = manifest[format!("{kind}_list")].as_array_mut().unwrap();
            let position = rows
                .iter()
                .position(|row| row["sub_path"] == anchor)
                .unwrap();
            assert_eq!(rows[position]["name"], anchor_name);
            let offset = usize::from(!matches!(parent, Parent::Later));
            rows.insert(
                position + offset,
                json!({"name": CHILD, "sub_path": sub_path}),
            );
            write_json(&path, &manifest);
            vendor.join(FILAMENT)
        },
    );
}
