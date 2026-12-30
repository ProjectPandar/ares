use super::super::loaded::loaded_catalog;
use crate::{ProfileKind, SliceError};
use serde::Serialize;
use std::collections::BTreeMap;

pub fn printer_vendors() -> Vec<String> {
    vec![
        "Anker".to_owned(),
        "Anycubic".to_owned(),
        "Artillery".to_owned(),
        "Bambulab".to_owned(),
        "BIQU".to_owned(),
        "Blocks".to_owned(),
        "Chuanying".to_owned(),
        "Co Print".to_owned(),
        "Comgrow".to_owned(),
        "CONSTRUCT3D".to_owned(),
        "Creality".to_owned(),
        "DeltaMaker".to_owned(),
        "Dremel".to_owned(),
        "Elegoo".to_owned(),
        "Flashforge".to_owned(),
        "FLSun".to_owned(),
        "FlyingBear".to_owned(),
        "Folgertech".to_owned(),
        "Geeetech".to_owned(),
        "Ginger Additive".to_owned(),
        "InfiMech".to_owned(),
        "Kingroon".to_owned(),
        "Lulzbot".to_owned(),
        "MagicMaker".to_owned(),
        "Mellow".to_owned(),
        "Orca Arena Printer".to_owned(),
        "Peopoly".to_owned(),
        "Positron 3D".to_owned(),
        "Prusa".to_owned(),
        "Qidi".to_owned(),
        "Raise3D".to_owned(),
        "RatRig".to_owned(),
        "re3D".to_owned(),
        "RolohaunDesign".to_owned(),
        "SecKit".to_owned(),
        "Snapmaker".to_owned(),
        "Sovol".to_owned(),
        "Thinker X400".to_owned(),
        "Tronxy".to_owned(),
        "TwoTrees".to_owned(),
        "UltiMaker".to_owned(),
        "Vivedino".to_owned(),
        "Volumic".to_owned(),
        "Voron".to_owned(),
        "Voxelab".to_owned(),
        "Vzbot".to_owned(),
        "Wanhao".to_owned(),
        "Z-Bolt".to_owned(),
    ]
}

pub fn printer_models() -> BTreeMap<String, Vec<String>> {
    let entries: &[(&str, &[&str])] = &[
        (
            "Anker",
            &["Anker M5", "Anker M5 All-Metal Hot End", "Anker M5C"],
        ),
        (
            "Anycubic",
            &[
                "Anycubic i3 Mega S",
                "Anycubic Chiron",
                "Anycubic Vyper",
                "Anycubic Kobra",
                "Anycubic Kobra Max",
                "Anycubic Kobra Plus",
                "Anycubic 4Max Pro",
                "Anycubic 4Max Pro 2",
                "Anycubic Kobra 2",
                "Anycubic Kobra 2 Plus",
                "Anycubic Kobra 2 Max",
                "Anycubic Kobra 2 Pro",
                "Anycubic Kobra 2 Neo",
                "Anycubic Kobra 3",
                "Anycubic Kobra 3 Max",
                "Anycubic Kobra S1",
                "Anycubic Predator",
            ],
        ),
        (
            "Artillery",
            &[
                "Artillery Sidewinder X1",
                "Artillery Genius",
                "Artillery Genius Pro",
                "Artillery Sidewinder X2",
                "Artillery Hornet",
                "Artillery Sidewinder X3 Pro",
                "Artillery Sidewinder X3 Plus",
                "Artillery Sidewinder X4 Pro",
                "Artillery Sidewinder X4 Plus",
            ],
        ),
        (
            "Bambulab",
            &[
                "Bambu Lab X1 Carbon",
                "Bambu Lab X1",
                "Bambu Lab X1E",
                "Bambu Lab P1P",
                "Bambu Lab P1S",
                "Bambu Lab A1 mini",
                "Bambu Lab A1",
            ],
        ),
        ("BIQU", &["BIQU B1", "BIQU BX", "BIQU Hurakan"]),
        (
            "Blocks",
            &["BLOCKS Pro S100", "BLOCKS RD50 V2", "BLOCKS RF50"],
        ),
        ("Chuanying", &["Chuanying X1"]),
        ("Co Print", &["Co Print ChromaSet"]),
        ("Comgrow", &["Comgrow T300", "Comgrow T500"]),
        ("CONSTRUCT3D", &["Construct 1 XL", "Construct 1"]),
        (
            "Creality",
            &[
                "Creality CR-10 V2",
                "Creality CR-10 Max",
                "Creality CR-10 SE",
                "Creality CR-6 SE",
                "Creality CR-6 Max",
                "Creality CR-M4",
                "Creality Ender-3 V2",
                "Creality Ender-3 V2 Neo",
                "Creality Ender-3 S1",
                "Creality Ender-3",
                "Creality Ender-3 Pro",
                "Creality Ender-3 S1 Pro",
                "Creality Ender-3 S1 Plus",
                "Creality Ender-3 V3 SE",
                "Creality Ender-3 V3 KE",
                "Creality Ender-3 V3",
                "Creality Ender-3 V3 Plus",
                "Creality Ender-5",
                "Creality Ender-5 Max",
                "Creality Ender-5 Plus",
                "Creality Ender-5 Pro (2019)",
                "Creality Ender-5S",
                "Creality Ender-5 S1",
                "Creality Ender-6",
                "Creality Sermoon V1",
                "Creality K1",
                "Creality K1C",
                "Creality K1 Max",
                "Creality K1 SE",
                "Creality K2 Plus",
                "Creality Hi",
            ],
        ),
        (
            "DeltaMaker",
            &["DeltaMaker 2", "DeltaMaker 2T", "DeltaMaker 2XT"],
        ),
        ("Dremel", &["Dremel 3D20", "Dremel 3D40", "Dremel 3D45"]),
        (
            "Elegoo",
            &[
                "Elegoo Centauri Carbon 2",
                "Elegoo Centauri Carbon",
                "Elegoo Centauri",
                "Elegoo Neptune",
                "Elegoo Neptune X",
                "Elegoo Neptune 2",
                "Elegoo Neptune 2S",
                "Elegoo Neptune 2D",
                "Elegoo Neptune 3",
                "Elegoo Neptune 3 Pro",
                "Elegoo Neptune 3 Plus",
                "Elegoo Neptune 3 Max",
                "Elegoo Neptune 4 Pro",
                "Elegoo Neptune 4",
                "Elegoo Neptune 4 Max",
                "Elegoo Neptune 4 Plus",
                "Elegoo OrangeStorm Giga",
            ],
        ),
        (
            "Flashforge",
            &[
                "Flashforge Adventurer 5M",
                "Flashforge Adventurer 5M Pro",
                "Flashforge AD5X",
                "Flashforge Adventurer 3 Series",
                "Flashforge Adventurer 4 Series",
                "Flashforge Guider 3 Ultra",
                "Flashforge Guider 2s",
                "Flashforge Artemis",
            ],
        ),
        (
            "FLSun",
            &[
                "FLSun Q5",
                "FLSun QQ-S Pro",
                "FLSun Super Racer (SR)",
                "FLSun V400",
                "FLSun T1",
                "FLSun S1",
            ],
        ),
        (
            "FlyingBear",
            &["FlyingBear Reborn3", "FlyingBear S1", "FlyingBear Ghost 6"],
        ),
        (
            "Folgertech",
            &["Folgertech i3", "Folgertech FT-5", "Folgertech FT-6"],
        ),
        (
            "Geeetech",
            &[
                "Geeetech Thunder",
                "Geeetech Mizar M",
                "Geeetech Mizar S",
                "Geeetech Mizar Pro",
                "Geeetech Mizar Max",
                "Geeetech Mizar",
                "Geeetech A10 Pro",
                "Geeetech A10 M",
                "Geeetech A10 T",
                "Geeetech A20",
                "Geeetech A20 M",
                "Geeetech A20 T",
                "Geeetech A30 Pro",
                "Geeetech A30 M",
                "Geeetech A30 T",
                "Geeetech M1",
            ],
        ),
        ("Ginger Additive", &["ginger G1"]),
        (
            "InfiMech",
            &["InfiMech TX", "InfiMech TX Hardened Steel Nozzle"],
        ),
        (
            "Kingroon",
            &[
                "Kingroon KP3S PRO S1",
                "Kingroon KP3S PRO V2",
                "Kingroon KP3S 3.0",
                "Kingroon KP3S V1",
                "Kingroon KLP1",
            ],
        ),
        (
            "Lulzbot",
            &[
                "Lulzbot Taz 6",
                "Lulzbot Taz 4 or 5",
                "Lulzbot Taz Pro Dual",
                "Lulzbot Taz Pro S",
            ],
        ),
        (
            "MagicMaker",
            &[
                "MM hqs hj",
                "MM hqs SF",
                "MM hj SK",
                "MM BoneKing",
                "MM slb",
            ],
        ),
        ("Mellow", &["M1"]),
        ("Orca Arena Printer", &["Orca Arena X1 Carbon"]),
        ("Peopoly", &["Peopoly Magneto X"]),
        ("Positron 3D", &["The Positron"]),
        (
            "Prusa",
            &[
                "Prusa CORE One",
                "Prusa CORE One HF",
                "Prusa CORE One L",
                "Prusa CORE One L HF",
                "MK4IS",
                "MK4S",
                "MK4S HF",
                "Prusa XL",
                "Prusa XL 5T",
                "MK3.5",
                "MK3S",
                "MINI",
                "MINIIS",
            ],
        ),
        (
            "Qidi",
            &[
                "Qidi X-Plus 4",
                "Qidi Q1 Pro",
                "Qidi X-Max 3",
                "Qidi X-Plus 3",
                "Qidi X-Smart 3",
                "Qidi X-Plus",
                "Qidi X-Max",
                "Qidi X-CF Pro",
            ],
        ),
        ("Raise3D", &["Raise3D Pro3", "Raise3D Pro3 Plus"]),
        (
            "RatRig",
            &[
                "RatRig V-Core 3 200",
                "RatRig V-Core 3 300",
                "RatRig V-Core 3 400",
                "RatRig V-Core 3 500",
                "RatRig V-Minion",
                "RatRig V-Cast",
                "RatRig V-Core 4 300",
                "RatRig V-Core 4 400",
                "RatRig V-Core 4 500",
                "RatRig V-Core 4 HYBRID 300",
                "RatRig V-Core 4 HYBRID 400",
                "RatRig V-Core 4 HYBRID 500",
                "RatRig V-Core 4 IDEX 300",
                "RatRig V-Core 4 IDEX 300 COPY MODE",
                "RatRig V-Core 4 IDEX 300 MIRROR MODE",
                "RatRig V-Core 4 IDEX 400",
                "RatRig V-Core 4 IDEX 400 COPY MODE",
                "RatRig V-Core 4 IDEX 400 MIRROR MODE",
                "RatRig V-Core 4 IDEX 500",
                "RatRig V-Core 4 IDEX 500 COPY MODE",
                "RatRig V-Core 4 IDEX 500 MIRROR MODE",
            ],
        ),
        (
            "re3D",
            &[
                "re3D Gigabot 4",
                "re3D Gigabot 4 XLT",
                "re3D Terabot 4",
                "re3D GigabotX 2",
                "re3D GigabotX 2 XLT",
                "re3D TerabotX 2",
            ],
        ),
        ("RolohaunDesign", &["Rook MK1 LDO"]),
        ("SecKit", &["SecKit SK-Tank", "Seckit Go3"]),
        (
            "Snapmaker",
            &[
                "Snapmaker J1",
                "Snapmaker A250",
                "Snapmaker A350",
                "Snapmaker A250 Dual",
                "Snapmaker A350 Dual",
                "Snapmaker A250 QSKit",
                "Snapmaker A350 QSKit",
                "Snapmaker A250 BKit",
                "Snapmaker A350 BKit",
                "Snapmaker A250 QS+B Kit",
                "Snapmaker A350 QS+B Kit",
                "Snapmaker A250 Dual QSKit",
                "Snapmaker A350 Dual QSKit",
                "Snapmaker A250 Dual BKit",
                "Snapmaker A350 Dual BKit",
                "Snapmaker A250 Dual QS+B Kit",
                "Snapmaker A350 Dual QS+B Kit",
                "Snapmaker Artisan",
            ],
        ),
        (
            "Sovol",
            &[
                "Sovol SV01 Pro",
                "Sovol SV02",
                "Sovol SV05",
                "Sovol SV06",
                "Sovol SV06 Plus",
                "Sovol SV06 ACE",
                "Sovol SV06 Plus ACE",
                "Sovol SV07",
                "Sovol SV07 Plus",
                "Sovol SV08",
            ],
        ),
        ("Thinker X400", &["Thinker X400"]),
        ("Tronxy", &["Tronxy X5SA 400 Marlin Firmware"]),
        ("TwoTrees", &["TwoTrees SP-5 Klipper", "TwoTrees SK1"]),
        ("UltiMaker", &["UltiMaker 2"]),
        ("Vivedino", &["Troodon 2.0 - RRF", "Troodon 2.0 - Klipper"]),
        (
            "Volumic",
            &[
                "EXO42 Performance",
                "EXO65 Performance",
                "SH65 Performance",
                "EXO42",
                "EXO65",
                "SH65",
                "VS30SC2",
                "VS30SC",
                "VS30ULTRA",
                "VS30MK3",
                "VS30MK2",
                "VS20MK2",
            ],
        ),
        (
            "Voron",
            &[
                "Voron 2.4 250",
                "Voron 2.4 300",
                "Voron 2.4 350",
                "Voron Trident 250",
                "Voron Trident 300",
                "Voron Trident 350",
                "Voron 0.1",
                "Voron Switchwire 250",
            ],
        ),
        ("Voxelab", &["Voxelab Aquila X2"]),
        ("Vzbot", &["Vzbot 235 AWD", "Vzbot 330 AWD"]),
        ("Wanhao", &["Wanhao D12-300"]),
        (
            "Z-Bolt",
            &[
                "Z-Bolt S300",
                "Z-Bolt S300 Dual",
                "Z-Bolt S400",
                "Z-Bolt S400 Dual",
                "Z-Bolt S600",
                "Z-Bolt S600 Dual",
            ],
        ),
    ];
    entries
        .iter()
        .map(|(vendor, models)| {
            (
                (*vendor).to_owned(),
                models.iter().map(|model| (*model).to_owned()).collect(),
            )
        })
        .collect()
}

pub fn printer_nozzles() -> Vec<String> {
    vec![
        "0.4", "0.15", "0.2", "0.25", "0.3", "0.35", "0.5", "0.6", "0.75", "0.8", "1.0", "1.2",
        "1.75",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

#[derive(Clone, Debug, Serialize)]
pub struct PrinterCreateOptions {
    pub vendors: Vec<String>,
    pub models: BTreeMap<String, Vec<String>>,
    pub nozzles: Vec<String>,
    pub bed_x: String,
    pub bed_y: String,
    pub origin_x: String,
    pub origin_y: String,
    pub max_height: String,
}

pub fn printer_create_options() -> PrinterCreateOptions {
    PrinterCreateOptions {
        vendors: printer_vendors(),
        models: printer_models(),
        nozzles: printer_nozzles(),
        bed_x: "200".to_owned(),
        bed_y: "200".to_owned(),
        origin_x: "0".to_owned(),
        origin_y: "0".to_owned(),
        max_height: "200".to_owned(),
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct PrinterCreateChoice {
    pub name: String,
    pub model: String,
    pub variant: String,
    pub nozzles: Vec<String>,
    pub root: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct PrinterCreateChoices {
    pub printers: Vec<PrinterCreateChoice>,
    pub template_filaments: Vec<String>,
    pub template_processes: Vec<String>,
}

fn values(value: Option<&crate::project::raw_settings::RawConfigValue>) -> Vec<String> {
    match value {
        Some(crate::project::raw_settings::RawConfigValue::List(list)) => list
            .iter()
            .filter_map(|v| match v {
                crate::project::raw_settings::RawConfigValue::Text(t) => Some(t.clone()),
                _ => None,
            })
            .collect(),
        Some(crate::project::raw_settings::RawConfigValue::Text(t)) => vec![t.clone()],
        _ => Vec::new(),
    }
}

pub fn printer_create_choices(catalog_json: &str) -> Result<PrinterCreateChoices, SliceError> {
    let loaded = loaded_catalog(catalog_json)?;
    let collection = loaded.collection(ProfileKind::Machine)?;
    let mut printers = Vec::new();
    for record in collection.records.iter().filter(|r| !r.default) {
        let position = loaded
            .catalog
            .selectable_position(ProfileKind::Machine, &record.name);
        let vendor = position
            .map(|p| loaded.catalog.vendor_name(p))
            .unwrap_or("");
        if vendor == "Template" {
            continue;
        }
        let nozzles = values(record.config.0.get("nozzle_diameter"));
        let variant = record.config.string("printer_variant");
        let model = record.config.string("printer_model");
        let root = record.config.string("inherits").is_empty();
        printers.push(PrinterCreateChoice {
            name: record.name.clone(),
            model: if model.is_empty() {
                record.name.clone()
            } else {
                model
            },
            variant,
            nozzles,
            root,
        });
    }
    let template = loaded
        .catalog
        .selectable_positions(ProfileKind::Filament)
        .into_iter()
        .filter(|&p| loaded.catalog.vendor_id(p) == Some("Template"))
        .filter_map(|p| loaded.catalog.document(p).name.clone().into())
        .collect::<Vec<String>>();
    let template_processes = loaded
        .catalog
        .selectable_positions(ProfileKind::Process)
        .into_iter()
        .filter(|&p| loaded.catalog.vendor_id(p) == Some("Template"))
        .filter_map(|p| loaded.catalog.document(p).name.clone().into())
        .collect();
    Ok(PrinterCreateChoices {
        printers,
        template_filaments: template,
        template_processes,
    })
}
