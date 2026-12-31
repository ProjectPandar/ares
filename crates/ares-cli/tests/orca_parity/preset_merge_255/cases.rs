use serde_json::{Value, json};

use super::runner::RowFiles;

pub(super) const CASES: [&str; 7] = ["a", "b", "c", "d", "e", "f", "g"];
pub(super) const KINDS: [&str; 3] = ["machine", "process", "filament"];
pub(super) const GUI_BOOKKEEPING: [&str; 9] = [
    "compatible_machine_expression_group",
    "compatible_printers_condition",
    "compatible_process_expression_group",
    "filament_ids",
    "filament_plugin_config_overrides",
    "filament_settings_id",
    "inherits_group",
    "print_compatible_printers",
    "print_settings_id",
];

pub(super) struct Context {
    pub(super) vendor: &'static str,
    pub(super) machine: (&'static str, &'static str),
    pub(super) process: (&'static str, &'static str),
    pub(super) filament: (&'static str, &'static str),
    pub(super) machine_variants: (&'static [&'static str], &'static [i64]),
    pub(super) process_variants: (&'static [&'static str], &'static [i64]),
    pub(super) filament_variants: (&'static [&'static str], &'static [i64]),
    pub(super) nozzles: usize,
}

const H2D_VARIANTS: (&[&str], &[i64]) = (
    &[
        "Direct Drive Standard",
        "Direct Drive High Flow",
        "Direct Drive E3D High Flow",
        "Direct Drive Standard",
        "Direct Drive High Flow",
        "Direct Drive TPU High Flow",
        "Direct Drive E3D High Flow",
    ],
    &[1, 1, 1, 2, 2, 2, 2],
);
const U1_VARIANTS: (&[&str], &[i64]) = (
    &[
        "Direct Drive Standard",
        "Direct Drive High Flow",
        "Direct Drive Standard",
        "Direct Drive High Flow",
        "Direct Drive Standard",
        "Direct Drive High Flow",
        "Direct Drive Standard",
        "Direct Drive High Flow",
    ],
    &[1, 1, 2, 2, 3, 3, 4, 4],
);
const X1C_VARIANTS: (&[&str], &[i64]) = (
    &["Direct Drive Standard", "Direct Drive High Flow"],
    &[1, 1],
);
const SERMOON_VARIANTS: (&[&str], &[i64]) =
    (&["Direct Drive Standard", "Direct Drive Standard"], &[1, 2]);
const BBL_FILAMENT_VARIANTS: (&[&str], &[i64]) = (
    &[
        "Direct Drive Standard",
        "Direct Drive High Flow",
        "Direct Drive Extra High Flow",
        "Bowden Standard",
        "Bowden High Flow",
        "Bowden Extra High Flow",
    ],
    &[],
);
const U1_FILAMENT_VARIANTS: (&[&str], &[i64]) =
    (&["Direct Drive Standard", "Direct Drive High Flow"], &[]);
const SERMOON_FILAMENT_VARIANTS: (&[&str], &[i64]) = (&["Direct Drive Standard"], &[]);

pub(super) const H2D: Context = Context {
    vendor: "BBL",
    machine: (
        "Bambu Lab H2D 0.4 nozzle",
        "machine/Bambu Lab H2D 0.4 nozzle.json",
    ),
    process: (
        "0.20mm Standard @BBL H2D",
        "process/0.20mm Standard @BBL H2D.json",
    ),
    filament: (
        "Bambu PLA Basic @BBL H2D",
        "filament/Bambu PLA Basic @BBL H2D.json",
    ),
    machine_variants: H2D_VARIANTS,
    process_variants: H2D_VARIANTS,
    filament_variants: BBL_FILAMENT_VARIANTS,
    nozzles: 2,
};
pub(super) const X1C: Context = Context {
    vendor: "BBL",
    machine: (
        "Bambu Lab X1 Carbon 0.4 nozzle",
        "machine/Bambu Lab X1 Carbon 0.4 nozzle.json",
    ),
    process: (
        "0.20mm Standard @BBL X1C",
        "process/0.20mm Standard @BBL X1C.json",
    ),
    filament: (
        "Bambu PLA Basic @BBL X1C",
        "filament/Bambu PLA Basic @BBL X1C.json",
    ),
    machine_variants: X1C_VARIANTS,
    process_variants: X1C_VARIANTS,
    filament_variants: BBL_FILAMENT_VARIANTS,
    nozzles: 1,
};
pub(super) const U1: Context = Context {
    vendor: "Snapmaker",
    machine: (
        "Snapmaker U1 (0.4 nozzle)",
        "machine/Snapmaker U1 (0.4 nozzle).json",
    ),
    process: (
        "0.20 Standard @Snapmaker U1 (0.4 nozzle)",
        "process/0.20 Standard @Snapmaker U1 (0.4 nozzle).json",
    ),
    filament: (
        "Generic PLA @U1 0.4 nozzle",
        "filament/Generic PLA @U1 0.4 nozzle.json",
    ),
    machine_variants: U1_VARIANTS,
    process_variants: U1_VARIANTS,
    filament_variants: U1_FILAMENT_VARIANTS,
    nozzles: 4,
};
pub(super) const SERMOON: Context = Context {
    vendor: "Creality",
    machine: (
        "Creality Sermoon D3 Pro 0.4 nozzle",
        "machine/Creality Sermoon D3 Pro 0.4 nozzle.json",
    ),
    process: (
        "0.20mm Standard @Creality Sermoon D3 Pro 0.4 nozzle",
        "process/0.20mm Standard @Creality Sermoon D3 Pro 0.4 nozzle.json",
    ),
    filament: (
        "CR-PLA @Sermoon D3-all",
        "filament/CR-PLA @Sermoon D3-all.json",
    ),
    machine_variants: SERMOON_VARIANTS,
    process_variants: SERMOON_VARIANTS,
    filament_variants: SERMOON_FILAMENT_VARIANTS,
    nozzles: 2,
};

fn parent_variants(ctx: &Context, kind: &str) -> (&'static [&'static str], &'static [i64]) {
    match kind {
        "machine" => ctx.machine_variants,
        "process" => ctx.process_variants,
        _ => ctx.filament_variants,
    }
}

fn vals_for(n: usize, stride: usize, base: i64) -> Vec<String> {
    (0..n)
        .flat_map(|i| (0..stride).map(move |j| (base + 100 * i as i64 + j as i64).to_string()))
        .collect()
}

fn make_doc(nm: &str, parent: &str, fields: Value, typ: &str) -> RowFiles {
    let mut value = json!({
        "type": typ,
        "from": "User",
        "name": nm,
        "version": "2.5.0.0",
        "instantiation": "true",
        "inherits": parent,
    });
    value
        .as_object_mut()
        .unwrap()
        .extend(fields.as_object().unwrap().clone());
    RowFiles {
        kind: typ.to_owned(),
        name: nm.to_owned(),
        value,
    }
}

fn older_variants(
    kind: &str,
    plist: &'static [&'static str],
    pids: &'static [i64],
) -> (Vec<&'static str>, Vec<i64>) {
    if kind == "filament" {
        return if plist.len() > 1 {
            (plist[..1].to_vec(), Vec::new())
        } else {
            (Vec::new(), Vec::new())
        };
    }
    let mut older = Vec::new();
    let mut ids = Vec::new();
    for (&variant, &id) in plist.iter().zip(pids) {
        if variant == "Direct Drive Standard" && !ids.contains(&id) {
            older.push(variant);
            ids.push(id);
        }
    }
    if older.is_empty() {
        older.push(plist[0]);
        ids.push(pids[0]);
    }
    (older, ids)
}

fn auxiliary_doc(ctx: &Context, aux: &str) -> RowFiles {
    let (aname, parent, mut fields) = if aux == "process" {
        (
            "My Process 739",
            ctx.process.0,
            json!({"compatible_printers": [], "print_settings_id": "My Process 739"}),
        )
    } else {
        (
            "My Filament 739",
            ctx.filament.0,
            json!({
                "compatible_printers": [],
                "filament_settings_id": ["My Filament 739"],
                "filament_id": "P739",
            }),
        )
    };
    if let Some(object) = fields.as_object_mut() {
        object.remove("unused");
    }
    make_doc(aname, parent, fields, aux)
}

fn doc(ctx: &Context, kind: &str, case: &str) -> Vec<RowFiles> {
    let (pname, _) = match kind {
        "machine" => ctx.machine,
        "process" => ctx.process,
        _ => ctx.filament,
    };
    let (plist, pids) = parent_variants(ctx, kind);
    let name = match kind {
        "machine" => "My Machine 739",
        "process" => "My Process 739",
        _ => "My Filament 739",
    };
    let puser = format!("{name} Parent");
    let variant_key = match kind {
        "machine" => "printer_extruder_variant",
        "process" => "print_extruder_variant",
        _ => "filament_extruder_variant",
    };
    let id_key = match kind {
        "machine" => Some("printer_extruder_id"),
        "process" => Some("print_extruder_id"),
        _ => None,
    };
    let keys: &[(&str, usize)] = match kind {
        "machine" => &[("hotend_cooling_rate", 1), ("machine_max_speed_x", 2)],
        "process" => &[("bridge_speed", 1), ("inner_wall_speed", 1)],
        _ => &[("filament_max_volumetric_speed", 1)],
    };
    match case {
        "a" => {
            let mut fields = json!({});
            for (key, stride) in keys {
                fields[*key] = json!(vals_for(1, *stride, 5));
            }
            vec![make_doc(name, pname, fields, kind)]
        }
        "b" => {
            let mut fields = json!({variant_key: plist});
            if let Some(id) = id_key {
                fields[id] = json!(pids.iter().map(ToString::to_string).collect::<Vec<_>>());
            }
            for (key, stride) in keys {
                fields[*key] = json!(vals_for(plist.len(), *stride, 10));
            }
            vec![make_doc(name, pname, fields, kind)]
        }
        "c" => {
            let (older, older_ids) = older_variants(kind, plist, pids);
            let mut fields = json!({variant_key: older});
            if let Some(id) = id_key
                && !older_ids.is_empty()
            {
                fields[id] = json!(
                    older_ids
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                );
            }
            for (key, stride) in keys {
                fields[*key] = json!(vals_for(older.len(), *stride, 20));
            }
            vec![make_doc(name, pname, fields, kind)]
        }
        "d" => {
            let mut fields = json!({});
            if kind == "filament" {
                fields[variant_key] = json!([plist.get(1).copied().unwrap_or(plist[0])]);
            } else {
                fields[variant_key] = json!([plist[plist.len() - 1]]);
                fields[id_key.unwrap()] = json!(["2"]);
            }
            for (key, stride) in keys {
                fields[*key] = json!(vals_for(1, *stride, 30));
            }
            vec![make_doc(name, pname, fields, kind)]
        }
        "e" if kind == "machine" => {
            let mut fields = json!({"nozzle_diameter": vec!["0.4"; ctx.nozzles + 1]});
            for (key, stride) in keys {
                fields[*key] = json!(vals_for(1, *stride, 40));
            }
            vec![make_doc(name, pname, fields, kind)]
        }
        "f" => {
            let mut pfields = json!({});
            let mut cfields = json!({});
            for (key, stride) in keys {
                pfields[*key] = json!(vals_for(1, *stride, 50));
                cfields[*key] = json!(vals_for(1, *stride, 60));
            }
            if kind != "machine" {
                pfields["compatible_printers"] = json!([]);
            }
            let mut docs = vec![
                make_doc(&puser, pname, pfields, kind),
                make_doc(name, &puser, cfields, kind),
            ];
            if kind == "machine" {
                for aux in ["process", "filament"] {
                    docs.push(auxiliary_doc(ctx, aux));
                }
            }
            docs
        }
        "g" if kind == "filament" => {
            let values: Vec<&str> = (0..plist.len())
                .map(|i| if i % 2 == 0 { "nil" } else { "0.8" })
                .collect();
            vec![make_doc(
                name,
                pname,
                json!({variant_key: plist, "filament_retraction_length": values}),
                kind,
            )]
        }
        _ => Vec::new(),
    }
}

pub(super) fn row_files(ctx: &Context, kind: &str, case: &str) -> Vec<RowFiles> {
    doc(ctx, kind, case)
}

pub(super) fn row_is_present(kind: &str, case: &str) -> bool {
    !(case == "e" && kind != "machine") && !(case == "g" && kind != "filament")
}
