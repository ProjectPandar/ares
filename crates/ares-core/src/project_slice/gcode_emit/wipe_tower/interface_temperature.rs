//! Contact-temperature command rewriting in `GCode.cpp::append_tcr2`.
use super::{tool_change::WAIT_TAG, writer::Writer};
use crate::PrinterGCodeSourceOptions;

pub(super) fn rewrite(
    custom: &str,
    tower: &str,
    tool: usize,
    (base, interface): (i32, i32),
    printer: &PrinterGCodeSourceOptions,
) -> (String, String) {
    // GCode.cpp:1837–1877 matches the heater address in the assembled toolchange text.
    let heater = super::super::temperature::physical_heater_for(printer, tool);
    let heater_token = format!(" T{heater}");
    let custom = custom
        .split_inclusive('\n')
        .filter(|line| {
            let line = line.trim_start_matches([' ', '\t']);
            !(line.starts_with("M109")
                && (line.contains(&heater_token)
                    || number(line, 'T').map(i64::from) == Some(heater))
                && number(line, 'S') == Some(base))
        })
        .collect();
    let token = format!(" T{tool}");
    let preheat = format!("preheat T{tool}");
    let flush = Writer::flush_planner_queue_command(printer.gcode_flavor);
    let mut rewritten = String::with_capacity(tower.len());
    for line in tower.split_inclusive('\n') {
        let mut line = line.to_owned();
        if line.contains(&preheat)
            && let Some(start) = line.find('S')
        {
            let end = start
                + 1
                + line[start + 1..]
                    .bytes()
                    .take_while(u8::is_ascii_digit)
                    .count();
            line.replace_range(start + 1..end, &interface.to_string());
        }
        let trimmed = line.trim_start_matches([' ', '\t']);
        let matches = !trimmed.contains('T') || trimmed.contains(&token);
        if trimmed.starts_with("M109")
            && !trimmed.contains(WAIT_TAG)
            && matches
            && number(trimmed, 'S') == Some(interface)
        {
            if rewritten.ends_with(flush) {
                rewritten.truncate(rewritten.len() - flush.len());
            }
        } else {
            rewritten.push_str(&line);
        }
    }
    (custom, rewritten)
}

fn number(line: &str, letter: char) -> Option<i32> {
    let start = line.find(letter)? + 1;
    let length = line[start..].bytes().take_while(u8::is_ascii_digit).count();
    line[start..start + length].parse().ok()
}
