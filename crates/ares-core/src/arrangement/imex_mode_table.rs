//! Printer settings IMEX mode table (`IMEXModesCtrl.cpp:49-908`, `Tab.cpp:6190-6319`): the pure
//! rules for `imex_mode_names`, `imex_mode_active_tools` and `imex_mode_gcodes`, and the finished
//! camelCase table the page draws.

mod view;

use std::collections::BTreeMap;

use crate::SliceError;
use crate::arrangement::imex_zones::{
    IMEX_PRIMARY_MODE, ImexRole, imex_primary_tool_for_mode, parse_imex_active_tools,
};
use view::{TableSource, build_table, grid_shape, next_tile_role};

pub use view::{
    ImexModeTable, ImexModeTableAction, ImexModeTableInput, ImexModeTableRow, ImexModeTableUpdate,
    ImexModeTool,
};

fn role_letter(role: ImexRole) -> char {
    match role {
        ImexRole::Primary => 'P',
        ImexRole::Copy => 'C',
        ImexRole::Mirror => 'M',
        ImexRole::Span => 'S',
    }
}

/// `roles_for_mode` (`IMEXModesCtrl.cpp:266-282`): parsed roles with the mode's Primary promoted.
pub(super) fn roles_for_mode(active_tools: &str) -> BTreeMap<i32, ImexRole> {
    let mut roles: BTreeMap<i32, ImexRole> =
        parse_imex_active_tools(active_tools).into_iter().collect();
    let primary = imex_primary_tool_for_mode(active_tools);
    if primary >= 0
        && let Some(role) = roles.get_mut(&primary)
    {
        *role = ImexRole::Primary;
    }
    roles
}

/// `active_tools_string` (`IMEXModesCtrl.cpp:839-853`): sorted physical index, shared letters.
pub(super) fn active_tools_string(roles: &BTreeMap<i32, ImexRole>) -> String {
    roles
        .iter()
        .map(|(tool, role)| format!("{tool}:{}", role_letter(*role)))
        .collect::<Vec<_>>()
        .join(",")
}

/// `add_row`'s empty-roster default (`IMEXModesCtrl.cpp:592-595`): T0 Primary.
pub(super) fn default_tools(active_tools: &str) -> String {
    let mut roles = roles_for_mode(active_tools);
    if roles.is_empty() {
        roles.insert(0, ImexRole::Primary);
    }
    active_tools_string(&roles)
}

/// `unique_mode_name` (`IMEXModesCtrl.cpp:284-298`): `base N` starting at N=2.
pub(super) fn unique_mode_name(base: &str, names: &[String], skip: Option<usize>) -> String {
    for n in 2.. {
        let candidate = format!("{base} {n}");
        let taken = names
            .iter()
            .enumerate()
            .any(|(index, name)| Some(index) != skip && name == &candidate);
        if !taken {
            return candidate;
        }
    }
    unreachable!("unbounded suffix search")
}

/// `fix_row_name` (`IMEXModesCtrl.cpp:300-321`): blank, reserved Primary (any case) or duplicate.
fn fix_row_name(name: &str, names: &[String], row: usize) -> String {
    if row == 0 {
        return IMEX_PRIMARY_MODE.to_owned();
    }
    let reserved = name.eq_ignore_ascii_case(IMEX_PRIMARY_MODE);
    let taken = names
        .iter()
        .enumerate()
        .any(|(index, other)| index != row && index != 0 && other == name);
    if !name.is_empty() && !reserved && !taken {
        return name.to_owned();
    }
    let base = if name.is_empty() || reserved {
        "Mode"
    } else {
        match name.rsplit_once(' ') {
            Some((stem, suffix))
                if !stem.is_empty()
                    && !suffix.is_empty()
                    && suffix.bytes().all(|b| b.is_ascii_digit()) =>
            {
                stem
            }
            _ => name,
        }
    };
    unique_mode_name(base, names, Some(row))
}

/// The finished table for the page (`serde` camelCase).
pub fn imex_mode_table(input: ImexModeTableInput) -> ImexModeTable {
    view::normalize_input(input)
}

fn reset_row(
    names: &mut [String],
    active_tools: &mut [String],
    gcodes: &mut [String],
    saved: (&[String], &[String], &[String]),
    row: usize,
) -> bool {
    let (saved_names, saved_active_tools, saved_gcodes) = saved;
    if row >= saved_names.len() || row >= names.len() {
        return false;
    }
    let before = (names.to_vec(), active_tools.to_vec(), gcodes.to_vec());
    if row != 0 {
        names[row] = fix_row_name(&saved_names[row], names, row);
    }
    if let Some(saved) = saved_gcodes.get(row) {
        gcodes[row] = saved.clone();
    }
    if let Some(saved) = saved_active_tools.get(row) {
        active_tools[row] = active_tools_string(&roles_for_mode(saved));
    }
    before != (names.to_vec(), active_tools.to_vec(), gcodes.to_vec())
}

fn remove_row(
    names: &mut Vec<String>,
    active_tools: &mut Vec<String>,
    gcodes: &mut Vec<String>,
    built_names: &mut Vec<String>,
    row: usize,
) -> Vec<String> {
    if row == 0 || row >= names.len() {
        return Vec::new();
    }
    let mut removed = Vec::new();
    for name in [built_names[row].clone(), names[row].clone()] {
        if !name.is_empty() && !removed.contains(&name) {
            removed.push(name);
        }
    }
    names.remove(row);
    active_tools.remove(row);
    gcodes.remove(row);
    built_names.remove(row);
    removed.retain(|name| !names.iter().any(|surviving| surviving == name));
    removed
}

fn cycle_tool(
    active_tools: &mut [String],
    row: usize,
    tool: i32,
    (gantry_count, tools_per_gantry, layout): (i32, i32, &str),
) -> bool {
    if row == 0 || row >= active_tools.len() {
        return false;
    }
    let (rows, cols, _, _) = grid_shape(gantry_count, tools_per_gantry, layout);
    if tool < 0 || tool >= rows * cols {
        return false;
    }
    let mut roles = roles_for_mode(&active_tools[row]);
    let current = roles.get(&tool).copied();
    if current == Some(ImexRole::Primary) {
        return false;
    }
    let primary_gantry = roles
        .iter()
        .find(|(_, role)| **role == ImexRole::Primary)
        .map_or(-1, |(primary, _)| *primary / cols);
    let other_primary = roles
        .iter()
        .any(|(other, role)| *other != tool && *role == ImexRole::Primary);
    let next = next_tile_role(current, |candidate| {
        view::role_allowed_on_tile(candidate, tool, other_primary, primary_gantry, (rows, cols))
    });
    match next {
        Some(role) => {
            roles.insert(tool, role);
        }
        None => {
            roles.remove(&tool);
        }
    }
    let next = active_tools_string(&roles);
    let changed = next != active_tools[row];
    active_tools[row] = next;
    changed
}

/// Applies one page action and returns the rebuilt table plus the names whose plates a remove
/// reset (built name and current name, minus surviving names).
pub fn apply_imex_mode_action(
    table: &ImexModeTable,
    action: ImexModeTableAction,
) -> Result<ImexModeTableUpdate, SliceError> {
    let mut names = table.names.clone();
    let mut active_tools = table.active_tools.clone();
    let mut gcodes = table.gcodes.clone();
    let mut built_names = table.built_names.clone();
    let mut removed_modes = Vec::new();
    let mut changed = false;
    match action {
        ImexModeTableAction::Add => {
            let name = unique_mode_name("Mode", &names, None);
            names.push(name.clone());
            active_tools.push("0:P".to_owned());
            gcodes.push(String::new());
            built_names.push(name);
            changed = true;
        }
        ImexModeTableAction::Rename { row, name } => {
            if row >= names.len() {
                return Err(SliceError::InvalidInput(format!(
                    "there is no mode row {row}"
                )));
            }
            if row != 0 {
                let fixed = fix_row_name(&name, &names, row);
                changed = fixed != names[row];
                names[row] = fixed;
            }
        }
        ImexModeTableAction::CycleTool { row, tool } => {
            if row >= active_tools.len() {
                return Err(SliceError::InvalidInput(format!(
                    "there is no mode row {row}"
                )));
            }
            changed = cycle_tool(
                &mut active_tools,
                row,
                tool,
                (
                    table.gantry_count,
                    table.tools_per_gantry,
                    &table.tool_layout,
                ),
            );
        }
        ImexModeTableAction::SetGcode { row, gcode } => {
            if row >= gcodes.len() {
                return Err(SliceError::InvalidInput(format!(
                    "there is no mode row {row}"
                )));
            }
            changed = gcodes[row] != gcode;
            gcodes[row] = gcode;
        }
        ImexModeTableAction::Remove { row } => {
            if row >= names.len() {
                return Err(SliceError::InvalidInput(format!(
                    "there is no mode row {row}"
                )));
            }
            removed_modes = remove_row(
                &mut names,
                &mut active_tools,
                &mut gcodes,
                &mut built_names,
                row,
            );
            changed = row != 0;
        }
        ImexModeTableAction::ResetRow { row } => {
            if row >= names.len() {
                return Err(SliceError::InvalidInput(format!(
                    "there is no mode row {row}"
                )));
            }
            changed = reset_row(
                &mut names,
                &mut active_tools,
                &mut gcodes,
                (
                    &table.saved_names,
                    &table.saved_active_tools,
                    &table.saved_gcodes,
                ),
                row,
            );
        }
    }
    let next = build_table(TableSource {
        names,
        active_tools,
        gcodes,
        built_names,
        saved_names: table.saved_names.clone(),
        saved_active_tools: table.saved_active_tools.clone(),
        saved_gcodes: table.saved_gcodes.clone(),
        gantry_count: table.gantry_count,
        tools_per_gantry: table.tools_per_gantry,
        tool_layout: table.tool_layout.clone(),
    });
    Ok(ImexModeTableUpdate {
        table: next,
        removed_modes,
        changed,
    })
}
