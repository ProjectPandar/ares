use std::{collections::HashMap, ffi::OsString};

use clap::{Arg, ArgAction as ClapAction, Command};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Action {
    Export3mf,
    ExportSlicedata,
    LoadSlicedata,
    ExportStl,
    ExportStls,
    Slice,
    Help,
    Uptodate,
    LoadDefaultFila,
    MinSave,
    Mtcpp,
    Mstpp,
    NoCheck,
    Strict,
    NormativeCheck,
    Info,
    InspectMesh,
    InspectPaint,
    ExportSettings,
    Pipe,
}

impl Action {
    const ALL: [Action; 20] = [
        Action::Export3mf,
        Action::ExportSlicedata,
        Action::LoadSlicedata,
        Action::ExportStl,
        Action::ExportStls,
        Action::Slice,
        Action::Help,
        Action::Uptodate,
        Action::LoadDefaultFila,
        Action::MinSave,
        Action::Mtcpp,
        Action::Mstpp,
        Action::NoCheck,
        Action::Strict,
        Action::NormativeCheck,
        Action::Info,
        Action::InspectMesh,
        Action::InspectPaint,
        Action::ExportSettings,
        Action::Pipe,
    ];

    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Export3mf => "export_3mf",
            Self::ExportSlicedata => "export_slicedata",
            Self::LoadSlicedata => "load_slicedata",
            Self::ExportStl => "export_stl",
            Self::ExportStls => "export_stls",
            Self::Slice => "slice",
            Self::Help => "help",
            Self::Uptodate => "uptodate",
            Self::LoadDefaultFila => "load_defaultfila",
            Self::MinSave => "min_save",
            Self::Mtcpp => "mtcpp",
            Self::Mstpp => "mstpp",
            Self::NoCheck => "no_check",
            Self::Strict => "strict",
            Self::NormativeCheck => "normative_check",
            Self::Info => "info",
            Self::InspectMesh => "inspect_mesh",
            Self::InspectPaint => "inspect_paint",
            Self::ExportSettings => "export_settings",
            Self::Pipe => "pipe",
        }
    }

    fn from_clap_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|action| action.clap_id() == id)
    }

    fn clap_id(self) -> &'static str {
        match self {
            Self::Slice => "selection",
            other => other.key(),
        }
    }

    pub(crate) fn flag(self) -> String {
        self.key().replace('_', "-")
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ConflictTiming {
    BeforeSlice,
    AfterSlice,
}

#[derive(Clone, Default)]
pub(crate) struct ActionOrder {
    positions: [Option<usize>; Action::ALL.len()],
}

impl ActionOrder {
    pub(crate) fn from_argv(command: &Command, argv: &[OsString]) -> Self {
        let mut long = HashMap::new();
        let mut short = HashMap::new();
        for arg in command.get_arguments() {
            let action = Action::from_clap_id(arg.get_id().as_str());
            let takes_next = takes_next_value(arg);
            let spec = (action, takes_next);
            if let Some(name) = arg.get_long() {
                long.insert(name.to_owned(), spec);
            }
            long.extend(
                arg.get_all_aliases()
                    .into_iter()
                    .flatten()
                    .map(|name| (name.to_owned(), spec)),
            );
            if let Some(name) = arg.get_short() {
                short.insert(name, spec);
            }
        }
        let mut order = Self::default();
        let mut parse_options = true;
        let mut index = 1;
        while index < argv.len() {
            let token = argv[index].to_string_lossy();
            if !parse_options || !token.starts_with('-') || token == "-" {
                index += 1;
                continue;
            }
            if token == "--" {
                parse_options = false;
                index += 1;
                continue;
            }
            let (spec, attached) = if let Some(body) = token.strip_prefix("--") {
                let (name, attached) = match body.split_once('=') {
                    Some((name, _)) => (name, true),
                    None => (body, false),
                };
                (long.get(name).copied(), attached)
            } else {
                let body = &token[1..];
                let mut chars = body.chars();
                let first = chars.next();
                let attached = chars.next().is_some();
                (first.and_then(|name| short.get(&name).copied()), attached)
            };
            if let Some((action, takes_next)) = spec {
                record_action(&mut order, action, index);
                index += usize::from(takes_next && !attached);
            }
            index += 1;
        }
        order
    }

    pub(crate) fn position(&self, action: Action) -> Option<usize> {
        self.positions[action as usize]
    }

    pub(crate) fn contains(&self, action: Action) -> bool {
        self.position(action).is_some()
    }

    pub(crate) fn ordered(&self) -> impl Iterator<Item = Action> + '_ {
        let mut present: Vec<_> = Action::ALL
            .into_iter()
            .filter_map(|action| self.position(action).map(|position| (position, action)))
            .collect();
        present.sort_unstable_by_key(|(position, _)| *position);
        present.into_iter().map(|(_, action)| action)
    }

    pub(crate) fn before_slice(&self, action: Action) -> bool {
        let Some(position) = self.position(action) else {
            return false;
        };
        self.position(Action::Slice)
            .is_none_or(|slice| position < slice)
    }

    pub(crate) fn help_between_info_and_slice(&self) -> bool {
        let Some(help) = self.position(Action::Help) else {
            return false;
        };
        let info_before = self.position(Action::Info).is_some_and(|info| info < help);
        let slice_after = self
            .position(Action::Slice)
            .is_some_and(|slice| help < slice);
        info_before && slice_after
    }

    pub(crate) fn slicedata_conflict(&self, repetitions: bool) -> Option<ConflictTiming> {
        let load = self.position(Action::LoadSlicedata);
        let export = self.position(Action::ExportSlicedata);
        let position = match (load, export) {
            (Some(load), Some(export)) => {
                if repetitions && load < export {
                    load
                } else {
                    load.max(export)
                }
            }
            (Some(load), None) if repetitions => load,
            _ => return None,
        };
        Some(match self.position(Action::Slice) {
            Some(slice) if slice < position => ConflictTiming::AfterSlice,
            _ => ConflictTiming::BeforeSlice,
        })
    }
}

fn record_action(order: &mut ActionOrder, action: Option<Action>, index: usize) {
    if let Some(action) = action {
        order.positions[action as usize].get_or_insert(index);
    }
}

fn takes_next_value(arg: &Arg) -> bool {
    let action = arg.get_action();
    if !matches!(action, ClapAction::Set | ClapAction::Append) {
        return false;
    }
    if arg.is_require_equals_set() {
        return false;
    }
    arg.get_num_args().is_none_or(|range| range.takes_values())
}
