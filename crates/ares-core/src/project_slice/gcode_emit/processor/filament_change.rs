//! `GCodeProcessor::process_filament_change` timing state, independent of the writer.

use super::{super::hybrid::ExportDiagnostics, GCodeFlavor, ProcessorConfig};

pub(super) struct FilamentChange<'a> {
    map: &'a [crate::options::OrcaInt],
    tools: ToolCommands<'a>,
    physical: Option<usize>,
    current: [Option<usize>; 64],
    last: [Option<usize>; 64],
    unloaded: bool,
    load: f32,
    unload: f32,
    change: f32,
    pub(super) changes: usize,
}

impl<'a> FilamentChange<'a> {
    pub(super) fn new(config: &ProcessorConfig<'a>, load: f64) -> Self {
        Self {
            map: &config.settings.project.gcode.filament_map.0,
            tools: ToolCommands::new(config.settings, config.diagnostics),
            physical: None,
            current: [None; 64],
            last: [None; 64],
            unloaded: true,
            load: load as f32,
            unload: config.settings.printer.gcode.machine_unload_filament_time.0 as f32,
            change: config.settings.printer.gcode.machine_tool_change_time.0 as f32,
            changes: 0,
        }
    }

    pub(super) fn current_filament(&self) -> usize {
        self.physical.and_then(|id| self.current[id]).unwrap_or(0)
    }

    pub(super) fn extruder_id(&self) -> i32 {
        self.physical.map_or(-1, |id| id as i32)
    }

    #[inline]
    pub(super) fn observe_non_tool_line(&mut self, line: &str) {
        if let Some(diagnostics) = &mut self.tools.diagnostics {
            diagnostics.line(line);
        }
    }

    /// Returns the selected filament and the change's extra time.
    pub(super) fn command(&mut self, code: &str, line: &str) -> Option<(usize, f32)> {
        let command = self.tools.command(code, line)?;
        if unloads_filament(code) {
            // Upstream sets this before consulting its unload-time getter.
            self.unloaded = true;
        }
        let filament = match self.tools.selected_filament(command) {
            Some(filament) => filament,
            // `GCodeProcessor.cpp:1829` binds M1020 to the same
            // filament-change accounting as T (`:5444-5466`).
            None => m1020_filament(command, code, self.tools.count)?,
        };
        self.select(filament)
    }

    pub(super) fn elegoo_purge(&mut self, filament: usize, seconds: f32) -> Option<(usize, f32)> {
        self.unload = 0.0;
        self.load = seconds;
        self.select(filament)
    }

    pub(super) fn physical_for(&self, filament: usize) -> usize {
        (self.map[filament].0 - 1) as usize
    }

    fn select(&mut self, filament: usize) -> Option<(usize, f32)> {
        let previous = self.physical.and_then(|id| self.current[id]);
        if previous == Some(filament) {
            return None;
        }
        let next_physical = self.physical_for(filament);
        if let Some(physical) = self.physical {
            self.last[physical] = previous;
        }
        let mut extra = 0.0_f32;
        if self.physical == Some(next_physical) {
            self.changes += 1;
            self.current[next_physical] = Some(filament);
            extra += self.unload_time();
            self.unloaded = false;
            extra += self.load;
        } else {
            let initial = self.physical.is_none();
            self.physical = Some(next_physical);
            if initial || self.last[next_physical].is_none() {
                self.current[next_physical] = Some(filament);
                self.unloaded = false;
                extra += self.load;
            } else if self.last[next_physical] != Some(filament) {
                self.changes += 1;
                self.current[next_physical] = Some(filament);
                extra += self.unload_time();
                self.unloaded = false;
                extra += self.load;
            }
            if !initial {
                extra += self.change;
            }
        }
        if let Some(diagnostics) = self.tools.diagnostics {
            diagnostics.change(filament);
        }
        Some((filament, extra))
    }

    pub(super) fn selection(&self) -> (usize, usize, usize) {
        let physical = self.physical.unwrap_or(0);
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
fn m1020_filament(command: &str, code: &str, count: usize) -> Option<usize> {
    if command != "M1020" || code.len() <= 5 {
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

struct ToolCommands<'a> {
    count: usize,
    manual: bool,
    flavor: GCodeFlavor,
    diagnostics: Option<ExportDiagnostics<'a>>,
}

impl<'a> ToolCommands<'a> {
    fn new(settings: &crate::ProjectSettings, diagnostics: Option<ExportDiagnostics<'a>>) -> Self {
        Self {
            count: settings.filament.gcode.filament_diameter.0.len(),
            manual: settings.printer.gcode.manual_filament_change.0,
            flavor: settings.printer.gcode.gcode_flavor,
            diagnostics,
        }
    }

    fn command<'s>(&mut self, code: &'s str, line: &'s str) -> Option<&'s str> {
        if let Some(diagnostics) = &mut self.diagnostics {
            diagnostics.line(line);
        }
        // GCodeProcessor.cpp:4592–4598 passes the whole manual tag payload.
        if self.manual
            && let Some(tool) = line.strip_prefix("; MANUAL_TOOL_CHANGE ")
            && tool.starts_with('T')
        {
            return Some(tool);
        }
        code.split_whitespace().next()
    }

    // GCodeProcessor.cpp:2892–2920,7116–7149 registers both cases and
    // uses the unsigned prefix. Overflow leaves the initial zero unchanged.
    fn selected_filament(&self, command: &str) -> Option<usize> {
        let digits = command.strip_prefix(['T', 't'])?;
        let end = digits.bytes().take_while(u8::is_ascii_digit).count();
        if end == 0 {
            return None;
        }
        let id = digits[..end].parse::<u32>().unwrap_or(0);
        if id <= 254 && (id as usize) < self.count {
            // Preserve the estimator's uppercase-only selection for valid changes.
            return command.starts_with('T').then_some(id as usize);
        }
        if let Some(diagnostics) = self.diagnostics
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
) {
    let mut filaments = FilamentChange::new(config, 0.0);
    for line in std::str::from_utf8(output)
        .expect("generated G-code is UTF-8")
        .lines()
    {
        let code = line.split(';').next().unwrap_or_default();
        filaments.command(code, line);
    }
}

pub(super) fn unloads_filament(code: &str) -> bool {
    let code = code
        .split([';', '\r', '\n', '\0'])
        .next()
        .unwrap_or_default();
    let mut words = code.split([' ', '\t']).filter(|word| !word.is_empty());
    words.next() == Some("M702") && words.any(|word| word.starts_with('C'))
}
