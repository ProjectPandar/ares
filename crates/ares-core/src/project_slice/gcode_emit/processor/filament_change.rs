//! `GCodeProcessor::process_filament_change` timing state, independent of the writer.

use super::motion_util::is_command;
use super::{super::hybrid::ExportDiagnostics, GCodeFlavor, ProcessorConfig};

pub(super) struct FilamentChange<'a> {
    map: &'a [crate::options::OrcaInt],
    tools: ToolCommands,
    physical: Option<i32>,
    current: [Option<usize>; 64],
    last: [Option<usize>; 64],
    unloaded: bool,
    load: f32,
    unload: f32,
    change: f32,
    pub(super) changes: usize,
    pub(super) extruder_changes: usize,
    pub(super) total_load_time: f32,
    pub(super) total_unload_time: f32,
    pub(super) total_tool_change_time: f32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ParsedToolChange {
    pub(super) filament: usize,
    pub(super) nozzle_id: Option<usize>,
    pub(super) change: Option<(usize, f32)>,
}

impl<'a> FilamentChange<'a> {
    pub(super) fn new(config: &ProcessorConfig<'a>, load: f64) -> Self {
        Self {
            map: &config.settings.project.gcode.filament_map.0,
            tools: ToolCommands::new(config.settings),
            physical: None,
            current: [None; 64],
            last: [None; 64],
            unloaded: true,
            load: load as f32,
            unload: config.settings.printer.gcode.machine_unload_filament_time.0 as f32,
            change: config.settings.printer.gcode.machine_tool_change_time.0 as f32,
            changes: 0,
            extruder_changes: 0,
            total_load_time: 0.0,
            total_unload_time: 0.0,
            total_tool_change_time: 0.0,
        }
    }

    pub(super) fn current_filament(&self) -> usize {
        self.physical
            .and_then(|id| self.current[slot(id)])
            .unwrap_or(0)
    }

    pub(super) fn extruder_id(&self) -> i32 {
        self.physical.unwrap_or(-1)
    }

    /// Returns the selected filament and the change's extra time.
    pub(super) fn command(
        &mut self,
        code: &str,
        line: &str,
        diagnostics: Option<&ExportDiagnostics<'_>>,
    ) -> Option<(usize, f32)> {
        self.command_with_nozzle(code, line, diagnostics)
            .and_then(|parsed| parsed.change)
    }

    /// Parses a `T` / `M1020` filament command along with its optional
    /// `H<nozzle>` logical-nozzle id (`GCodeProcessor.cpp:7065-7155`).
    pub(super) fn command_with_nozzle(
        &mut self,
        code: &str,
        line: &str,
        diagnostics: Option<&ExportDiagnostics<'_>>,
    ) -> Option<ParsedToolChange> {
        let (command, flavor_tool) = self.tools.command(code, line)?;
        if unloads_filament(code) {
            // Upstream sets this before consulting its unload-time getter.
            self.unloaded = true;
        }
        let filament = self
            .tools
            .selected_filament(command, diagnostics)
            // `GCodeProcessor.cpp:1829` binds M1020 to the same
            // filament-change accounting as T (`:5444-5466`).
            .or_else(|| m1020_filament(command, code, self.tools.count))?;
        let nozzle_id = if flavor_tool {
            None
        } else {
            super::motion_util::strtod_word(code, 'H')
                .and_then(|value| usize::try_from(value as i32).ok())
        };
        Some(ParsedToolChange {
            filament,
            nozzle_id,
            change: self.select(filament, diagnostics),
        })
    }

    pub(super) fn elegoo_purge(
        &mut self,
        filament: usize,
        seconds: f32,
        diagnostics: Option<&ExportDiagnostics<'_>>,
    ) -> Option<(usize, f32)> {
        self.unload = 0.0;
        self.load = seconds;
        self.select(filament, diagnostics)
    }

    fn raw_physical(&self, filament: usize) -> i32 {
        self.map.get(filament).map_or(0, |id| id.0.wrapping_sub(1))
    }

    pub(super) fn physical_for(&self, filament: usize) -> usize {
        slot(self.raw_physical(filament))
    }

    fn select(
        &mut self,
        filament: usize,
        diagnostics: Option<&ExportDiagnostics<'_>>,
    ) -> Option<(usize, f32)> {
        let previous = self.physical.and_then(|id| self.current[slot(id)]);
        if previous == Some(filament) {
            return None;
        }
        let next_raw = self.raw_physical(filament);
        let next_physical = slot(next_raw);
        if let Some(physical) = self.physical {
            self.last[slot(physical)] = previous;
        }
        let mut extra = 0.0_f32;
        if self.physical == Some(next_raw) {
            self.changes += 1;
            self.current[next_physical] = Some(filament);
            let unload = self.unload_time();
            extra += unload;
            self.total_unload_time += unload;
            self.unloaded = false;
            extra += self.load;
            self.total_load_time += self.load;
        } else {
            let initial = self.physical.is_none();
            self.physical = Some(next_raw);
            if initial || self.last[next_physical].is_none() {
                self.current[next_physical] = Some(filament);
                self.unloaded = false;
                extra += self.load;
                self.total_load_time += self.load;
            } else if self.last[next_physical] != Some(filament) {
                self.changes += 1;
                self.current[next_physical] = Some(filament);
                let unload = self.unload_time();
                extra += unload;
                self.total_unload_time += unload;
                self.unloaded = false;
                extra += self.load;
                self.total_load_time += self.load;
            }
            if !initial {
                extra += self.change;
                self.extruder_changes += 1;
                self.total_tool_change_time += self.change;
            }
        }
        if let Some(diagnostics) = diagnostics {
            diagnostics.change(filament);
        }
        Some((filament, extra))
    }

    pub(super) fn selection(&self) -> (usize, usize, usize) {
        let physical = slot(self.physical.unwrap_or(0));
        (
            physical,
            self.current[physical].unwrap_or(0),
            self.last[physical].unwrap_or(0),
        )
    }

    pub(super) fn initialized(&self) -> bool {
        self.physical.is_some()
    }

    fn unload_time(&self) -> f32 {
        if self.unloaded { 0.0 } else { self.unload }
    }
}

/// `GCodeProcessor.cpp:5444-5466`: M1020 selects the filament from the
/// raw line's `substr(7)` when the line is longer than 5 characters;
/// `stoi` skips leading whitespace and one optional sign and tolerates
/// trailing junk, and ids outside `[0, filaments_count)` select nothing.
fn slot(physical: i32) -> usize {
    usize::try_from(physical)
        .ok()
        .filter(|&index| index < 64)
        .unwrap_or(0)
}

fn m1020_filament(command: &str, code: &str, count: usize) -> Option<usize> {
    if !is_command(command, "M1020") || code.len() <= 5 {
        return None;
    }
    let rest = code.get(7..)?.trim_start();
    let (sign, digits) = match rest.as_bytes().first() {
        Some(b'-') => (-1_i64, &rest[1..]),
        Some(b'+') => (1_i64, &rest[1..]),
        _ => (1_i64, rest),
    };
    let end = digits.bytes().take_while(u8::is_ascii_digit).count();
    if end == 0 {
        // `stoi` would throw; no producer emits a nonnumeric payload.
        return None;
    }
    let filament = sign * digits[..end].parse::<i64>().unwrap_or(i64::MAX);
    (0..=254)
        .contains(&filament)
        .then_some(filament as usize)
        .filter(|filament| *filament < count)
}

struct ToolCommands {
    count: usize,
    manual: bool,
    flavor: GCodeFlavor,
}

impl ToolCommands {
    fn new(settings: &crate::ProjectSettings) -> Self {
        Self {
            count: settings.filament.gcode.filament_diameter.0.len(),
            manual: settings.printer.gcode.manual_filament_change.0,
            flavor: settings.printer.gcode.gcode_flavor,
        }
    }

    fn command<'s>(&self, code: &'s str, line: &'s str) -> Option<(&'s str, bool)> {
        // GCodeProcessor.cpp:4592–4598 passes the whole manual tag payload.
        if self.manual
            && let Some(tool) = line.strip_prefix("; MANUAL_TOOL_CHANGE ")
            && tool.starts_with('T')
        {
            return Some((tool, false));
        }
        let first = code.split_whitespace().next()?;
        let selects_tool = match self.flavor {
            GCodeFlavor::Sailfish => is_command(first, "M108"),
            GCodeFlavor::MakerWare => is_command(first, "M135"),
            _ => false,
        };
        if selects_tool {
            // GCodeProcessor.cpp:6882-6944: the M-code path searches the raw
            // line for the first `T` and parses the remainder as `process_T`.
            let position = line.find('T')?;
            return Some((&line[position..], true));
        }
        Some((first, false))
    }

    // GCodeProcessor.cpp:2892–2920,7116–7149 registers both cases and
    // uses the unsigned prefix. Overflow leaves the initial zero unchanged.
    fn selected_filament(
        &self,
        command: &str,
        diagnostics: Option<&ExportDiagnostics<'_>>,
    ) -> Option<usize> {
        let digits = command.strip_prefix(['T', 't'])?;
        let end = digits.bytes().take_while(u8::is_ascii_digit).count();
        if end == 0 {
            return None;
        }
        let id = digits[..end].parse::<u32>().unwrap_or(0);
        if id <= 254 && (id as usize) < self.count {
            return Some(id as usize);
        }
        if let Some(diagnostics) = diagnostics
            && !matches!(
                (self.flavor, id),
                (
                    GCodeFlavor::MarlinLegacy | GCodeFlavor::MarlinFirmware,
                    255 | 1000 | 1001 | 1100 | 65279 | 65535
                ) | (
                    GCodeFlavor::RepRapFirmware | GCodeFlavor::RepRapSprinter,
                    u32::MAX
                )
            )
        {
            (diagnostics.report)(crate::GCodeDiagnostic::InvalidTool(command));
        }
        None
    }
}

pub(in crate::project_slice::gcode_emit) fn report_failed_export(
    output: &[u8],
    config: &ProcessorConfig<'_>,
    mut diagnostics: ExportDiagnostics<'_>,
) {
    let mut filaments = FilamentChange::new(config, 0.0);
    for line in std::str::from_utf8(output)
        .expect("generated G-code is UTF-8")
        .lines()
    {
        diagnostics.line(line);
        let code = line.split(';').next().unwrap_or_default();
        filaments.command(code, line, Some(&diagnostics));
    }
}

pub(super) fn unloads_filament(code: &str) -> bool {
    let code = code
        .split([';', '\r', '\n', '\0'])
        .next()
        .unwrap_or_default();
    let mut words = code.split([' ', '\t']).filter(|word| !word.is_empty());
    words.next().is_some_and(|word| is_command(word, "M702"))
        && words.any(|word| word.starts_with('C'))
}
