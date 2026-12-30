use ares_core::PrinterStructure;
use ares_core::config_rules::{ConfigRulePage, FilamentRuleFacts};

use super::super::cases::{Case, CaseCall};
use super::common::{answers, case, config, facts, update};

pub fn targeted_cases() -> Vec<Case> {
    let mut cases = Vec::new();
    let mut belt = facts(0);
    belt.printer.belt_printer = true;
    cases.push(case(
        "belt raft and draft shield",
        &[("raft_layers", "2"), ("draft_shield", "enabled")],
        belt,
        update(&["ok"]),
    ));

    let base = facts(0);
    cases.push(case(
        "update resets values",
        &[
            ("layer_height", "0"),
            ("ironing_spacing", "0"),
            ("support_ironing_spacing", "0"),
            ("initial_layer_print_height", "0"),
            ("xy_hole_compensation", "3"),
            ("xy_contour_compensation", "-3"),
            ("elefant_foot_compensation", "2"),
        ],
        base.clone(),
        update(&["ok", "ok", "ok", "ok", "ok", "ok", "ok"]),
    ));

    let mut wrap = facts(0);
    wrap.printer.support_wrapping_detection = false;
    cases.push(case(
        "wrapping detection cleared silently",
        &[("enable_wrapping_detection", "1")],
        wrap,
        update(&[]),
    ));

    let mut object_page = base.clone();
    object_page.page = ConfigRulePage::Object;
    cases.push(case(
        "spiral yes",
        &[("spiral_mode", "1"), ("wall_loops", "2")],
        base.clone(),
        update(&["yes"]),
    ));
    cases.push(case(
        "spiral no",
        &[("spiral_mode", "1"), ("wall_loops", "2")],
        base.clone(),
        update(&["no"]),
    ));
    cases.push(case(
        "spiral object page",
        &[("spiral_mode", "1"), ("wall_loops", "2")],
        object_page.clone(),
        update(&["ok"]),
    ));
    let mut i3 = base.clone();
    i3.printer.printer_structure = PrinterStructure::I3;
    cases.push(case(
        "alternate extra wall global yes",
        &[("alternate_extra_wall", "1")],
        base.clone(),
        update(&["yes"]),
    ));
    cases.push(case(
        "alternate extra wall global no",
        &[("alternate_extra_wall", "1")],
        base.clone(),
        update(&["no"]),
    ));
    cases.push(case(
        "alternate extra wall global ok",
        &[("alternate_extra_wall", "1")],
        base.clone(),
        update(&["ok"]),
    ));
    cases.push(case(
        "alternate extra wall object",
        &[("alternate_extra_wall", "1")],
        object_page.clone(),
        update(&["no"]),
    ));

    let mut bbl = base.clone();
    bbl.is_bbl_printer = true;
    cases.push(case(
        "bbl cone tower silently reset",
        &[
            ("enable_prime_tower", "1"),
            ("wipe_tower_wall_type", "cone"),
        ],
        bbl,
        update(&[]),
    ));

    let mut support = base.clone();
    support.page = ConfigRulePage::Global;
    cases.push(case(
        "support corrections",
        &[
            ("enable_support", "1"),
            ("detect_overhang_wall", "0"),
            ("support_style", "organic"),
        ],
        support.clone(),
        update(&[]),
    ));
    cases.push(case(
        "support tree style reset",
        &[
            ("enable_support", "1"),
            ("support_type", "tree(auto)"),
            ("support_style", "snug"),
        ],
        support.clone(),
        update(&[]),
    ));

    let mut invalid = base.clone();
    invalid.filaments.push(FilamentRuleFacts::default());
    invalid.mixed_filaments = vec![false, true];
    invalid
        .plate_filament_ids
        .insert("support_filament".to_owned(), 1);
    cases.push(case(
        "invalid and mixed filament ids reset",
        &[
            ("support_filament", "3"),
            ("support_interface_filament", "2"),
            ("sparse_infill_filament_id", "2"),
        ],
        invalid,
        update(&[]),
    ));

    let mut sublayer = base.clone();
    sublayer.has_variable_layer = true;
    cases.push(Case {
        label: "mixed sublayer warning checkbox".to_owned(),
        config: config(&[("enable_mixed_color_sublayer", "1")]),
        facts: sublayer.clone(),
        call: CaseCall::Update {
            answers: answers(&["ok"]),
            checkboxes: vec![true],
        },
    });
    cases.push(Case {
        label: "mixed sublayer warning no checkbox".to_owned(),
        config: config(&[("enable_mixed_color_sublayer", "1")]),
        facts: sublayer.clone(),
        call: CaseCall::Update {
            answers: answers(&["ok"]),
            checkboxes: vec![false],
        },
    });
    let mut no_warn = sublayer;
    no_warn.no_warn_mixed_sublayer_variable_layer = true;
    cases.push(case(
        "mixed sublayer warning suppressed",
        &[("enable_mixed_color_sublayer", "1")],
        no_warn,
        update(&[]),
    ));

    cases.push(case(
        "seam slope start height reset",
        &[
            ("seam_slope_type", "all"),
            ("seam_slope_start_height", "200%"),
        ],
        base.clone(),
        update(&["ok"]),
    ));
    cases.push(case(
        "seam slope start zero percent reset",
        &[
            ("layer_height", "0"),
            ("seam_slope_type", "all"),
            ("seam_slope_start_height", "0%"),
        ],
        base.clone(),
        update(&["ok", "ok"]),
    ));
    cases.push(case(
        "infill lock depth reset",
        &[("skin_infill_depth", "0.3"), ("infill_lock_depth", "1")],
        base.clone(),
        update(&["ok"]),
    ));
    cases.push(case(
        "fuzzy skin mode yes",
        &[("fuzzy_skin_mode", "extrusion")],
        base.clone(),
        update(&["yes"]),
    ));
    cases.push(case(
        "fuzzy skin mode no",
        &[("fuzzy_skin_mode", "combined")],
        base.clone(),
        update(&["no"]),
    ));
    cases.push(case(
        "fuzzy skin mode ok",
        &[("fuzzy_skin_mode", "extrusion")],
        base.clone(),
        update(&["ok"]),
    ));

    cases.push(case(
        "check layer height below limit",
        &[("layer_height", "0.01")],
        base.clone(),
        CaseCall::CheckLayerHeight {
            answers: answers(&["yes"]),
            checkboxes: Vec::new(),
        },
    ));
    cases.push(case(
        "check layer height above limit adjust",
        &[("layer_height", "1")],
        base.clone(),
        CaseCall::CheckLayerHeight {
            answers: answers(&["yes"]),
            checkboxes: Vec::new(),
        },
    ));
    cases.push(case(
        "check layer height above limit ignore",
        &[("layer_height", "1")],
        base.clone(),
        CaseCall::CheckLayerHeight {
            answers: answers(&["no"]),
            checkboxes: Vec::new(),
        },
    ));
    cases.push(case(
        "check layer height zero",
        &[("layer_height", "0")],
        base.clone(),
        CaseCall::CheckLayerHeight {
            answers: answers(&["ok"]),
            checkboxes: Vec::new(),
        },
    ));
    cases.push(case(
        "check layer height in range",
        &[],
        base.clone(),
        CaseCall::CheckLayerHeight {
            answers: answers(&[]),
            checkboxes: Vec::new(),
        },
    ));
    cases.push(case(
        "check layer height min limit ignored when limit zero",
        &[("layer_height", "0")],
        {
            let mut f = base.clone();
            f.printer.min_layer_height = vec![0.0];
            f
        },
        CaseCall::CheckLayerHeight {
            answers: answers(&[]),
            checkboxes: Vec::new(),
        },
    ));
    cases.extend(super::tab_cases::tab_and_spiral_cases());
    cases
}
