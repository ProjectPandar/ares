//! Types and finished camelCase table of the printer settings IMEX mode table.
use serde::{Deserialize, Serialize};

use super::{default_tools, roles_for_mode, unique_mode_name};
use crate::arrangement::imex_zones::{IMEX_PRIMARY_MODE, ImexRole};

const ROLE_TABLE: [ImexRole; 4] = [
    ImexRole::Primary,
    ImexRole::Copy,
    ImexRole::Mirror,
    ImexRole::Span,
];

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImexModeTableInput {
    #[serde(default)]
    pub names: Vec<String>,
    #[serde(default)]
    pub active_tools: Vec<String>,
    #[serde(default)]
    pub gcodes: Vec<String>,
    #[serde(default)]
    pub built_names: Vec<String>,
    #[serde(default)]
    pub saved_names: Vec<String>,
    #[serde(default)]
    pub saved_active_tools: Vec<String>,
    #[serde(default)]
    pub saved_gcodes: Vec<String>,
    #[serde(default)]
    pub gantry_count: i32,
    #[serde(default)]
    pub tools_per_gantry: i32,
    #[serde(default)]
    pub tool_layout: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImexModeTool {
    pub tool: i32,
    pub label: String,
    pub role: Option<ImexRole>,
    pub offered: Vec<ImexRole>,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImexModeTableRow {
    pub index: usize,
    pub name: String,
    pub label: String,
    pub gcode: String,
    pub primary: bool,
    pub may_remove: bool,
    pub has_reset: bool,
    pub reset_dirty: bool,
    pub suggestions: Vec<String>,
    pub tools: Vec<ImexModeTool>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImexModeTable {
    pub names: Vec<String>,
    pub active_tools: Vec<String>,
    pub gcodes: Vec<String>,
    pub built_names: Vec<String>,
    pub saved_names: Vec<String>,
    pub saved_active_tools: Vec<String>,
    pub saved_gcodes: Vec<String>,
    pub gantry_count: i32,
    pub tools_per_gantry: i32,
    pub tool_layout: String,
    pub legend: Vec<ImexRole>,
    pub rows: Vec<ImexModeTableRow>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ImexModeTableAction {
    Add,
    Rename { row: usize, name: String },
    CycleTool { row: usize, tool: i32 },
    SetGcode { row: usize, gcode: String },
    Remove { row: usize },
    ResetRow { row: usize },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImexModeTableUpdate {
    pub table: ImexModeTable,
    pub removed_modes: Vec<String>,
    pub changed: bool,
}

fn role_offered(role: ImexRole, gantry_count: i32) -> bool {
    role != ImexRole::Span || gantry_count >= 2
}

pub(super) fn role_allowed_on_tile(
    role: ImexRole,
    tool: i32,
    other_primary: bool,
    primary_gantry: i32,
    (gantry_count, tools_per_gantry): (i32, i32),
) -> bool {
    if !role_offered(role, gantry_count) {
        return false;
    }
    match role {
        ImexRole::Primary => !other_primary,
        ImexRole::Span => primary_gantry >= 0 && tool / tools_per_gantry == primary_gantry,
        ImexRole::Copy | ImexRole::Mirror => true,
    }
}

pub(super) fn next_tile_role(
    current: Option<ImexRole>,
    allowed: impl Fn(ImexRole) -> bool,
) -> Option<ImexRole> {
    let start = current
        .and_then(|role| ROLE_TABLE.iter().position(|candidate| *candidate == role))
        .map_or(0, |index| index + 1);
    ROLE_TABLE[start..]
        .iter()
        .copied()
        .find(|role| allowed(*role))
}

pub(super) fn grid_shape(
    gantry_count: i32,
    tools_per_gantry: i32,
    layout: &str,
) -> (i32, i32, bool, bool) {
    let rows = gantry_count.max(1);
    let cols = tools_per_gantry.max(1);
    let flip_x = matches!(layout, "front-right" | "rear-right");
    let flip_y = matches!(layout, "rear-left" | "rear-right");
    (rows, cols, flip_x, flip_y)
}

fn suggested_mode_names((rows, cols): (i32, i32), names: &[String], skip: usize) -> Vec<String> {
    let mut pool = vec!["copy", "mirror"];
    if cols * rows >= 4 {
        pool.extend(["iq-copy", "iq-mirror"]);
    }
    if cols >= 2 && rows >= 2 {
        pool.extend(["mc-copy", "mc-mirror"]);
    }
    pool.into_iter()
        .filter(|candidate| {
            !names
                .iter()
                .enumerate()
                .any(|(index, name)| index != skip && index != 0 && name == candidate)
        })
        .map(str::to_owned)
        .collect()
}

fn row_tools(
    active_tools: &str,
    primary_row: bool,
    (rows, cols, flip_x, flip_y): (i32, i32, bool, bool),
) -> Vec<ImexModeTool> {
    let roles = roles_for_mode(active_tools);
    let primary = roles
        .iter()
        .find(|(_, role)| **role == ImexRole::Primary)
        .map(|(tool, _)| *tool);
    let primary_gantry = primary.map_or(-1, |tool| tool / cols);
    let mut tools = Vec::with_capacity((rows * cols) as usize);
    for row in (0..rows).rev() {
        for col in 0..cols {
            let raw_row = if flip_y { rows - 1 - row } else { row };
            let raw_col = if flip_x { cols - 1 - col } else { col };
            let tool = raw_row * cols + raw_col;
            let role = roles.get(&tool).copied();
            let other_primary = roles
                .iter()
                .any(|(other, other_role)| *other != tool && *other_role == ImexRole::Primary);
            let offered = ROLE_TABLE
                .into_iter()
                .filter(|candidate| {
                    role_allowed_on_tile(
                        *candidate,
                        tool,
                        other_primary,
                        primary_gantry,
                        (rows, cols),
                    )
                })
                .collect();
            tools.push(ImexModeTool {
                tool,
                label: format!("T{}", tool + 1),
                role,
                offered,
                enabled: !primary_row && role != Some(ImexRole::Primary),
            });
        }
    }
    tools
}

pub(super) struct TableSource {
    pub names: Vec<String>,
    pub active_tools: Vec<String>,
    pub gcodes: Vec<String>,
    pub built_names: Vec<String>,
    pub saved_names: Vec<String>,
    pub saved_active_tools: Vec<String>,
    pub saved_gcodes: Vec<String>,
    pub gantry_count: i32,
    pub tools_per_gantry: i32,
    pub tool_layout: String,
}

pub(super) fn build_table(source: TableSource) -> ImexModeTable {
    let TableSource {
        names,
        active_tools,
        gcodes,
        built_names,
        saved_names,
        saved_active_tools,
        saved_gcodes,
        gantry_count,
        tools_per_gantry,
        tool_layout,
    } = source;
    let shape = grid_shape(gantry_count, tools_per_gantry, &tool_layout);
    let rows = names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let primary = index == 0;
            let has_reset = index < saved_names.len();
            let mut reset_dirty =
                !primary && saved_names.get(index).is_some_and(|saved| saved != name);
            reset_dirty |= saved_active_tools
                .get(index)
                .is_some_and(|saved| saved != &active_tools[index]);
            reset_dirty |= saved_gcodes
                .get(index)
                .is_some_and(|saved| saved != &gcodes[index]);
            ImexModeTableRow {
                index,
                name: name.clone(),
                label: if primary {
                    "Primary".to_owned()
                } else {
                    name.clone()
                },
                gcode: gcodes[index].clone(),
                primary,
                may_remove: !primary,
                has_reset,
                reset_dirty,
                suggestions: if primary {
                    Vec::new()
                } else {
                    suggested_mode_names((shape.0, shape.1), &names, index)
                },
                tools: row_tools(&active_tools[index], primary, shape),
            }
        })
        .collect();
    let legend = ROLE_TABLE
        .into_iter()
        .filter(|role| role_offered(*role, shape.0))
        .collect();
    ImexModeTable {
        names,
        active_tools,
        gcodes,
        built_names,
        saved_names,
        saved_active_tools,
        saved_gcodes,
        gantry_count: shape.0,
        tools_per_gantry: shape.1,
        tool_layout,
        legend,
        rows,
    }
}

pub(super) fn normalize_input(input: ImexModeTableInput) -> ImexModeTable {
    let mut raw: Vec<(String, String, String, String)> = input
        .names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let tools = input.active_tools.get(index).cloned().unwrap_or_default();
            let gcode = input.gcodes.get(index).cloned().unwrap_or_default();
            let built = input
                .built_names
                .get(index)
                .filter(|value| !value.is_empty())
                .cloned()
                .unwrap_or_else(|| name.clone());
            (name.clone(), tools, gcode, built)
        })
        .collect();
    let primary_index = raw
        .iter()
        .position(|(name, _, _, _)| name == IMEX_PRIMARY_MODE);
    let primary = primary_index
        .map(|index| raw.remove(index))
        .unwrap_or_else(|| {
            (
                IMEX_PRIMARY_MODE.to_owned(),
                String::new(),
                String::new(),
                IMEX_PRIMARY_MODE.to_owned(),
            )
        });
    let mut rows: Vec<(String, String, String, String)> = Vec::with_capacity(raw.len() + 1);
    rows.push((
        IMEX_PRIMARY_MODE.to_owned(),
        default_tools(&primary.1),
        primary.2,
        IMEX_PRIMARY_MODE.to_owned(),
    ));
    for (name, tools, gcode, built) in raw {
        let original_name = name;
        let mut names: Vec<String> = rows.iter().map(|row| row.0.clone()).collect();
        let fixed = if original_name.is_empty() {
            unique_mode_name("Mode", &names, None)
        } else {
            original_name.clone()
        };
        names.push(fixed.clone());
        let built = if built.is_empty() || built == original_name {
            fixed.clone()
        } else {
            built
        };
        rows.push((fixed, default_tools(&tools), gcode, built));
    }
    let (names, active_tools, gcodes, built_names) = rows.into_iter().fold(
        (Vec::new(), Vec::new(), Vec::new(), Vec::new()),
        |(mut names, mut tools, mut gcodes, mut built), (name, active, gcode, built_name)| {
            names.push(name);
            tools.push(active);
            gcodes.push(gcode);
            built.push(built_name);
            (names, tools, gcodes, built)
        },
    );
    build_table(TableSource {
        names,
        active_tools,
        gcodes,
        built_names,
        saved_names: input.saved_names,
        saved_active_tools: input.saved_active_tools,
        saved_gcodes: input.saved_gcodes,
        gantry_count: input.gantry_count,
        tools_per_gantry: input.tools_per_gantry,
        tool_layout: input.tool_layout,
    })
}
