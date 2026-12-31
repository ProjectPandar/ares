use ares_core::config_rules::FilamentRuleFacts;
use ares_core::{OptionMode, PrinterStructure};

use super::super::cases::{Case, CaseCall};
use super::common::{answers, case, facts};

pub(super) fn tab_and_spiral_cases() -> Vec<Case> {
    let base = facts(0);
    let mut i3 = base.clone();
    i3.printer.printer_structure = PrinterStructure::I3;
    let mut cases = Vec::new();
    cases.push(case(
        "show spiral dialog yes",
        &[],
        base.clone(),
        CaseCall::ShowSpiral {
            is_object_config: false,
            answers: answers(&["yes"]),
            checkboxes: Vec::new(),
        },
    ));
    cases.push(case(
        "show spiral dialog i3 object",
        &[],
        i3,
        CaseCall::ShowSpiral {
            is_object_config: true,
            answers: answers(&["ok"]),
            checkboxes: Vec::new(),
        },
    ));

    let mut support_filament = base.clone();
    support_filament.filaments = vec![FilamentRuleFacts {
        filament_type: "PLA".to_owned(),
        filament_is_support: true,
        filament_soluble: false,
    }];
    cases.push(case(
        "tab support filament no",
        &[("support_filament", "1")],
        support_filament.clone(),
        CaseCall::Tab {
            opt_key: "support_filament",
            value: "1",
            answers: answers(&["no"]),
            checkboxes: Vec::new(),
        },
    ));
    cases.push(case(
        "tab support filament yes",
        &[("support_filament", "1")],
        support_filament.clone(),
        CaseCall::Tab {
            opt_key: "support_filament",
            value: "1",
            answers: answers(&["yes"]),
            checkboxes: Vec::new(),
        },
    ));
    let mut tpu_model = support_filament.clone();
    tpu_model.model_materials = vec!["TPU".to_owned()];
    cases.push(case(
        "tab support filament tpu model skips dialog",
        &[("support_filament", "1")],
        tpu_model,
        CaseCall::Tab {
            opt_key: "support_filament",
            value: "1",
            answers: answers(&[]),
            checkboxes: Vec::new(),
        },
    ));
    let mut interface = support_filament;
    interface.filaments.push(FilamentRuleFacts {
        filament_type: "PLA".to_owned(),
        filament_is_support: true,
        filament_soluble: false,
    });
    interface.model_materials = vec!["TPU".to_owned()];
    cases.push(case(
        "tab support interface yes",
        &[
            ("support_filament", "1"),
            ("support_interface_filament", "2"),
            ("support_top_z_distance", "0.2"),
        ],
        interface.clone(),
        CaseCall::Tab {
            opt_key: "support_interface_filament",
            value: "2",
            answers: answers(&["yes"]),
            checkboxes: Vec::new(),
        },
    ));
    cases.push(case(
        "tab support interface no",
        &[
            ("support_filament", "1"),
            ("support_interface_filament", "2"),
            ("support_top_z_distance", "0.2"),
        ],
        interface,
        CaseCall::Tab {
            opt_key: "support_interface_filament",
            value: "2",
            answers: answers(&["no"]),
            checkboxes: Vec::new(),
        },
    ));
    let mut soluble = base.clone();
    soluble.filaments = vec![
        FilamentRuleFacts {
            filament_type: "PLA".to_owned(),
            ..FilamentRuleFacts::default()
        },
        FilamentRuleFacts {
            filament_type: "PVA".to_owned(),
            filament_soluble: true,
            ..FilamentRuleFacts::default()
        },
    ];
    cases.push(case(
        "tab soluble interface suggestion",
        &[
            ("support_filament", "1"),
            ("support_interface_filament", "2"),
        ],
        soluble,
        CaseCall::Tab {
            opt_key: "support_interface_filament",
            value: "2",
            answers: answers(&["yes"]),
            checkboxes: Vec::new(),
        },
    ));
    cases.push(case(
        "tab make overhang printable cancel",
        &[("make_overhang_printable", "1")],
        base.clone(),
        CaseCall::Tab {
            opt_key: "make_overhang_printable",
            value: "1",
            answers: answers(&["no"]),
            checkboxes: Vec::new(),
        },
    ));
    cases.push(case(
        "tab make overhang printable enable",
        &[("make_overhang_printable", "1")],
        base.clone(),
        CaseCall::Tab {
            opt_key: "make_overhang_printable",
            value: "1",
            answers: answers(&["yes"]),
            checkboxes: Vec::new(),
        },
    ));
    cases.push(case(
        "tab support type simple resets style",
        &[("support_style", "grid")],
        {
            let mut f = base.clone();
            f.mode = OptionMode::Simple;
            f
        },
        CaseCall::Tab {
            opt_key: "support_type",
            value: "tree(auto)",
            answers: answers(&[]),
            checkboxes: Vec::new(),
        },
    ));
    cases
}
