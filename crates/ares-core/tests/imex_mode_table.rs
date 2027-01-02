//! Printer settings IMEX mode table (`IMEXModesCtrl.cpp:49-908`, `Tab.cpp:6190-6319`).
use ares_core::arrangement::imex_mode_table::{
    ImexModeTable, ImexModeTableAction as Action, ImexModeTableInput as Input,
    apply_imex_mode_action, imex_mode_table,
};
use ares_core::arrangement::imex_zones::ImexRole;

const IDEX_NAMES: [&str; 3] = ["primary", "copy", "mirror"];
const IDEX_TOOLS: [&str; 3] = ["0:P", "0:P,1:C", "0:P,1:M"];
const IDEX_GCODES: [&str; 3] = [
    "SET_PRINT_MODE MODE=PRIMARY",
    "SET_PRINT_MODE MODE=COPY",
    "SET_PRINT_MODE MODE=MIRROR",
];
const IQEX_NAMES: [&str; 7] = [
    "primary",
    "copy",
    "mirror",
    "iq-copy",
    "iq-mirror",
    "mc-copy",
    "mc-mirror",
];
const IQEX_TOOLS: [&str; 7] = [
    "0:P",
    "0:P,1:C",
    "0:P,1:M",
    "0:P,1:C,2:C,3:C",
    "0:P,1:C,2:M,3:M",
    "0:P,1:S,2:C,3:C",
    "0:P,1:S,2:M,3:M",
];
const IQEX_GCODES: [&str; 7] = [
    "SET_PRINT_MODE MODE=PRIMARY",
    "SET_PRINT_MODE MODE=COPY01",
    "SET_PRINT_MODE MODE=MIRROR01",
    "SET_PRINT_MODE MODE=COPY0123",
    "SET_PRINT_MODE MODE=MIRROR0123",
    "SET_PRINT_MODE MODE=MULTICOLOR_COPY01",
    "SET_PRINT_MODE MODE=MULTICOLOR_MIRROR01",
];

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn base(gantry: i32, names: &[&str], tools: &[&str], gcodes: &[&str], layout: &str) -> Input {
    Input {
        names: strings(names),
        active_tools: strings(tools),
        gcodes: strings(gcodes),
        built_names: Vec::new(),
        saved_names: strings(names),
        saved_active_tools: strings(tools),
        saved_gcodes: strings(gcodes),
        gantry_count: gantry,
        tools_per_gantry: 2,
        tool_layout: layout.to_owned(),
    }
}

fn idex() -> Input {
    base(1, &IDEX_NAMES, &IDEX_TOOLS, &IDEX_GCODES, "front-left")
}

fn iqex() -> Input {
    base(2, &IQEX_NAMES, &IQEX_TOOLS, &IQEX_GCODES, "rear-left")
}

trait AsTable {
    fn as_table(&self) -> ImexModeTable;
}

impl AsTable for Input {
    fn as_table(&self) -> ImexModeTable {
        imex_mode_table(self.clone())
    }
}

impl AsTable for ImexModeTable {
    fn as_table(&self) -> ImexModeTable {
        self.clone()
    }
}

fn act(input: &impl AsTable, action: Action) -> (ImexModeTable, Vec<String>, bool) {
    let table = input.as_table();
    let update = apply_imex_mode_action(&table, action).unwrap();
    (update.table, update.removed_modes, update.changed)
}

#[test]
fn case1_add_mode_appends_unique_name_default_tools_and_no_reset() {
    for input in [idex(), iqex()] {
        let (table, removed, changed) = act(&input, Action::Add);
        assert!(changed);
        assert!(removed.is_empty());
        let mut names = input.names.clone();
        names.push("Mode 2".to_owned());
        let mut tools = input.active_tools.clone();
        tools.push("0:P".to_owned());
        let mut gcodes = input.gcodes.clone();
        gcodes.push(String::new());
        assert_eq!(table.names, names);
        assert_eq!(table.active_tools, tools);
        assert_eq!(table.gcodes, gcodes);
        let row = table.rows.last().unwrap();
        assert_eq!(row.label, "Mode 2");
        assert!(!row.primary);
        assert!(row.may_remove);
        assert!(!row.has_reset);
        assert_eq!(row.tools[0].role, Some(ImexRole::Primary));
        assert!(!row.tools[0].enabled);
        assert_eq!(row.tools[1].role, None);
        assert!(row.tools[1].enabled);
        let again = apply_imex_mode_action(&table, Action::Add).unwrap();
        assert_eq!(again.table.names.last().unwrap(), "Mode 3");
    }
}

#[test]
fn case2_duplicate_rename_is_repaired_to_next_free_suffix() {
    for input in [idex(), iqex()] {
        let (table, _, changed) = act(
            &input,
            Action::Rename {
                row: 2,
                name: "copy".into(),
            },
        );
        assert!(changed);
        assert_eq!(table.names[2], "copy 2");
        assert_eq!(table.active_tools, input.active_tools);
        assert_eq!(table.gcodes, input.gcodes);

        let (with_two, _, _) = act(
            &input,
            Action::Rename {
                row: 1,
                name: "copy 2".into(),
            },
        );
        let (dup, _, _) = act(
            &with_two,
            Action::Rename {
                row: 2,
                name: "copy 2".into(),
            },
        );
        assert_eq!(dup.names[2], "copy 3");

        let (case_only, _, _) = act(
            &input,
            Action::Rename {
                row: 2,
                name: "Copy".into(),
            },
        );
        assert_eq!(case_only.names[2], "Copy");
    }
}

#[test]
fn case3_blank_name_is_repaired_to_first_free_mode_name() {
    for input in [idex(), iqex()] {
        let (table, _, _) = act(
            &input,
            Action::Rename {
                row: 2,
                name: String::new(),
            },
        );
        assert_eq!(table.names[2], "Mode 2");
        let (added, _, _) = act(&input, Action::Add);
        let (blank_after_add, _, _) = act(
            &added,
            Action::Rename {
                row: 2,
                name: String::new(),
            },
        );
        assert_eq!(blank_after_add.names[2], "Mode 3");
        let (table2, _, _) = act(
            &input,
            Action::Rename {
                row: 2,
                name: "Mode 2".into(),
            },
        );
        let (blank_taken, _, _) = act(
            &table2,
            Action::Rename {
                row: 1,
                name: String::new(),
            },
        );
        assert_eq!(blank_taken.names[1], "Mode 3");
    }
}

#[test]
fn case4_reserved_primary_in_any_case_is_repaired_to_mode_n() {
    for input in [idex(), iqex()] {
        for candidate in ["Primary", "primary", "PRIMARY", "pRiMaRy"] {
            let (table, _, _) = act(
                &input,
                Action::Rename {
                    row: 2,
                    name: candidate.into(),
                },
            );
            assert_eq!(table.names[2], "Mode 2", "{candidate}");
        }
        let (with_mode2, _, _) = act(
            &input,
            Action::Rename {
                row: 2,
                name: "Mode 2".into(),
            },
        );
        let (reserved, _, _) = act(
            &with_mode2,
            Action::Rename {
                row: 1,
                name: "Primary".into(),
            },
        );
        assert_eq!(reserved.names[1], "Mode 3");
    }
}

#[test]
fn case5_cycle_tool_ides_sequences_and_primary_rules() {
    let input = idex();
    let (copy, _, _) = act(&input, Action::CycleTool { row: 1, tool: 1 });
    assert_eq!(copy.active_tools[1], "0:P,1:M");
    let (copy2, _, _) = act(&copy, Action::CycleTool { row: 1, tool: 1 });
    assert_eq!(copy2.active_tools[1], "0:P");
    let (copy3, _, _) = act(&copy2, Action::CycleTool { row: 1, tool: 1 });
    assert_eq!(copy3.active_tools[1], "0:P,1:C");

    let (mirror, _, _) = act(&input, Action::CycleTool { row: 2, tool: 1 });
    assert_eq!(mirror.active_tools[2], "0:P");
    let (mirror2, _, _) = act(&mirror, Action::CycleTool { row: 2, tool: 1 });
    assert_eq!(mirror2.active_tools[2], "0:P,1:C");
    let (mirror3, _, _) = act(&mirror2, Action::CycleTool { row: 2, tool: 1 });
    assert_eq!(mirror3.active_tools[2], "0:P,1:M");

    let (added, _, _) = act(&input, Action::Add);
    let (mode2, _, _) = act(&added, Action::CycleTool { row: 3, tool: 1 });
    assert_eq!(mode2.active_tools[3], "0:P,1:C");
    let (mode2b, _, _) = act(&mode2, Action::CycleTool { row: 3, tool: 1 });
    assert_eq!(mode2b.active_tools[3], "0:P,1:M");
    let (mode2c, _, _) = act(&mode2b, Action::CycleTool { row: 3, tool: 1 });
    assert_eq!(mode2c.active_tools[3], "0:P");

    let (primary_click, _, changed) = act(&input, Action::CycleTool { row: 1, tool: 0 });
    assert!(!changed);
    assert_eq!(primary_click.active_tools, input.active_tools);
    let (primary_row, _, changed) = act(&input, Action::CycleTool { row: 0, tool: 0 });
    assert!(!changed);
    assert_eq!(primary_row.active_tools, input.active_tools);
}

#[test]
fn case6_cycle_tool_iqex_span_and_gantry_rules() {
    let input = iqex();
    let (span_off, _, _) = act(&input, Action::CycleTool { row: 5, tool: 1 });
    assert_eq!(span_off.active_tools[5], "0:P,2:C,3:C");
    let (t3_mirror, _, _) = act(&input, Action::CycleTool { row: 5, tool: 2 });
    assert_eq!(t3_mirror.active_tools[5], "0:P,1:S,2:M,3:C");
    let (t3_off, _, _) = act(&t3_mirror, Action::CycleTool { row: 5, tool: 2 });
    assert_eq!(t3_off.active_tools[5], "0:P,1:S,3:C");
    let (t3_copy, _, _) = act(&t3_off, Action::CycleTool { row: 5, tool: 2 });
    assert_eq!(t3_copy.active_tools[5], "0:P,1:S,2:C,3:C");

    let table = imex_mode_table(input);
    assert_eq!(
        table.legend,
        vec![
            ImexRole::Primary,
            ImexRole::Copy,
            ImexRole::Mirror,
            ImexRole::Span
        ]
    );
    let mc = &table.rows[5];
    let by_tool = |tool: i32| mc.tools.iter().find(|cell| cell.tool == tool).unwrap();
    assert_eq!(by_tool(1).role, Some(ImexRole::Span));
    assert_eq!(
        by_tool(1).offered,
        vec![ImexRole::Copy, ImexRole::Mirror, ImexRole::Span]
    );
    assert_eq!(by_tool(2).offered, vec![ImexRole::Copy, ImexRole::Mirror]);
    assert_eq!(by_tool(3).offered, vec![ImexRole::Copy, ImexRole::Mirror]);
    assert!(!by_tool(0).enabled);

    let mut front = iqex();
    front.tool_layout = "front-left".into();
    let front = imex_mode_table(front);
    assert_eq!(
        front.rows[5]
            .tools
            .iter()
            .map(|cell| cell.tool)
            .collect::<Vec<_>>(),
        vec![2, 3, 0, 1]
    );
}

#[test]
fn case7_set_gcode_remove_and_plate_reset_names() {
    for input in [idex(), iqex()] {
        let (set, _, changed) = act(
            &input,
            Action::SetGcode {
                row: 1,
                gcode: "G28".into(),
            },
        );
        assert!(changed);
        assert_eq!(set.gcodes[1], "G28");
        let (empty, _, _) = act(
            &set,
            Action::SetGcode {
                row: 1,
                gcode: String::new(),
            },
        );
        assert_eq!(empty.gcodes[1], "");
        let (same, _, changed) = act(
            &input,
            Action::SetGcode {
                row: 1,
                gcode: input.gcodes[1].clone(),
            },
        );
        assert!(!changed);
        assert_eq!(same.gcodes, input.gcodes);
    }

    let input = idex();
    let table = imex_mode_table(input.clone());
    let (removed_table, removed, changed) = act(&input, Action::Remove { row: 1 });
    assert!(changed);
    assert_eq!(removed, vec!["copy"]);
    assert_eq!(removed_table.names, vec!["primary", "mirror"]);
    assert_eq!(removed_table.active_tools, vec!["0:P", "0:P,1:M"]);
    assert_eq!(
        removed_table.gcodes,
        vec!["SET_PRINT_MODE MODE=PRIMARY", "SET_PRINT_MODE MODE=MIRROR"]
    );
    assert!(!table.rows[0].may_remove);
    assert!(table.rows[1].may_remove);
    assert!(table.rows[2].has_reset);
    assert!(!table.rows[2].reset_dirty);
    let remaining = &removed_table.rows[1];
    assert_eq!(remaining.name, "mirror");
    assert!(remaining.has_reset);
    assert!(remaining.reset_dirty);

    let (primary_removed, names, changed) = act(&input, Action::Remove { row: 0 });
    assert!(!changed);
    assert!(names.is_empty());
    assert_eq!(primary_removed.names, input.names);
}

#[test]
fn case8_rename_then_delete_reports_built_and_current_names() {
    for input in [idex(), iqex()] {
        let (renamed, _, _) = act(
            &input,
            Action::Rename {
                row: 1,
                name: "extra".into(),
            },
        );
        let (table, removed, changed) = act(&renamed, Action::Remove { row: 1 });
        assert!(changed);
        assert_eq!(removed, vec!["copy", "extra"]);
        assert!(!table.names.contains(&"copy".to_owned()));
        assert!(!table.names.contains(&"extra".to_owned()));

        let (renamed_copy, _, _) = act(
            &input,
            Action::Rename {
                row: 1,
                name: "copy 2".into(),
            },
        );
        let (_, removed, _) = act(&renamed_copy, Action::Remove { row: 1 });
        assert_eq!(removed, vec!["copy", "copy 2"]);

        let (renamed_same, _, _) = act(
            &input,
            Action::Rename {
                row: 2,
                name: "copy".into(),
            },
        );
        let (_, removed, _) = act(&renamed_same, Action::Remove { row: 2 });
        assert_eq!(removed, vec!["mirror", "copy 2"]);
    }
}

#[test]
fn case9_reset_row_restores_saved_values_and_primary_row() {
    for input in [idex(), iqex()] {
        let (edited, _, _) = act(&input, Action::CycleTool { row: 1, tool: 1 });
        let (edited, _, _) = act(
            &edited,
            Action::SetGcode {
                row: 1,
                gcode: "X".into(),
            },
        );
        let (reset, _, changed) = act(&edited, Action::ResetRow { row: 1 });
        assert!(changed);
        assert_eq!(reset.names, input.names);
        assert_eq!(reset.active_tools, input.active_tools);
        assert_eq!(reset.gcodes, input.gcodes);
        let (_, _, changed) = act(&reset, Action::ResetRow { row: 1 });
        assert!(!changed);

        let (primary_edited, _, _) = act(
            &input,
            Action::SetGcode {
                row: 0,
                gcode: "X".into(),
            },
        );
        let (primary_reset, _, changed) = act(&primary_edited, Action::ResetRow { row: 0 });
        assert!(changed);
        assert_eq!(primary_reset.gcodes[0], input.gcodes[0]);
        assert_eq!(primary_reset.active_tools[0], input.active_tools[0]);
    }
}

#[test]
fn case10_reset_edge_cases_saved_index_and_name_collision() {
    let input = idex();
    let (added, _, _) = act(&input, Action::Add);
    assert!(!added.rows[3].has_reset);
    let (_, _, changed) = act(&added, Action::ResetRow { row: 3 });
    assert!(!changed);

    let mut short = idex();
    short.saved_names = strings(&["primary", "copy"]);
    short.saved_active_tools = strings(&["0:P", "0:P,1:C"]);
    short.saved_gcodes = strings(&["SET_PRINT_MODE MODE=PRIMARY", "SET_PRINT_MODE MODE=COPY"]);
    let short_table = imex_mode_table(short);
    assert!(short_table.rows[1].has_reset);
    assert!(!short_table.rows[2].has_reset);

    let mut collision = idex();
    collision.names = strings(&["primary", "mirror", "extra"]);
    collision.active_tools = strings(&["0:P", "0:P,1:M", "0:P,1:C"]);
    collision.gcodes = strings(&[
        "SET_PRINT_MODE MODE=PRIMARY",
        "SET_PRINT_MODE MODE=MIRROR",
        "X",
    ]);
    let table = imex_mode_table(collision.clone());
    let (renamed, _, _) = act(
        &collision,
        Action::Rename {
            row: 2,
            name: "copy".into(),
        },
    );
    assert_eq!(renamed.names[2], "copy");
    let (reset, _, changed) = act(&renamed, Action::ResetRow { row: 1 });
    assert!(changed);
    assert_eq!(reset.names[1], "copy 2");
    assert_eq!(reset.active_tools[1], "0:P,1:C");
    assert_eq!(reset.gcodes[1], "SET_PRINT_MODE MODE=COPY");
    assert_eq!(table.rows[1].name, "mirror");
}

#[test]
fn table_view_is_camel_case_and_reports_role_grid() {
    let table = imex_mode_table(idex());
    let value = serde_json::to_value(&table).unwrap();
    assert!(value.get("activeTools").is_some());
    assert!(value.get("builtNames").is_some());
    let row = &value["rows"][0];
    assert_eq!(row["mayRemove"], false);
    assert_eq!(row["hasReset"], true);
    assert_eq!(row["resetDirty"], false);
    let copy = &value["rows"][1];
    assert_eq!(copy["mayRemove"], true);
    assert_eq!(copy["tools"][0]["role"], "primary");
    assert_eq!(copy["tools"][0]["enabled"], false);
    assert_eq!(copy["tools"][1]["role"], "copy");
    assert_eq!(
        copy["tools"][1]["offered"],
        serde_json::json!(["copy", "mirror"])
    );
    assert_eq!(copy["tools"][1]["enabled"], true);
    assert!(value["rows"][1].get("gcode").is_some());
}
