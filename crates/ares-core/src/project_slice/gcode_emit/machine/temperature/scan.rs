pub(in crate::project_slice::gcode_emit::machine) fn sets_temperature(
    gcode: &str,
    commands: &[&str],
    include_g10: bool,
) -> bool {
    // GCode.cpp:780-840 scans a NUL-terminated string, not whitespace tokens.
    let bytes = gcode.as_bytes();
    let at = |index: usize| bytes.get(index).copied().unwrap_or(0);
    let commands = [commands[0], commands[1]].map(|command| command[1..].parse::<i32>().unwrap());
    let mut position = 0;
    let mut temperature_set = false;
    while at(position) != 0 {
        while matches!(at(position), b' ' | b'\t') {
            position += 1;
        }
        if at(position) == b'M' || (include_g10 && at(position) == b'G') {
            let is_gcode = at(position) == b'G';
            position += 1;
            let (number, end) = strtol(bytes, position);
            let number = number as i32;
            // Preserve C++'s (conversion && is_gcode) ? G10 : M-code test.
            let matched = if end != position && is_gcode {
                number == 10
            } else {
                commands.contains(&number)
            };
            if matched {
                position = end;
                temperature_set |= !is_gcode;
                let (end, parameter_sets_temperature) =
                    scan_temperature_parameters(bytes, position);
                position = end;
                temperature_set |= parameter_sets_temperature;
            }
        }
        while !matches!(at(position), b'\r' | b'\n' | 0) {
            position += 1;
        }
        while matches!(at(position), b'\r' | b'\n') {
            position += 1;
        }
    }
    temperature_set
}

// GCode.cpp:561-583, the matched-command parameter loop.
fn scan_temperature_parameters(bytes: &[u8], mut position: usize) -> (usize, bool) {
    let at = |index: usize| bytes.get(index).copied().unwrap_or(0);
    let mut temperature_set = false;
    while !matches!(at(position), b';' | b'\r' | b'\n' | 0) {
        while matches!(at(position), b' ' | b'\t') {
            position += 1;
        }
        if at(position) == b'S' {
            position += 1;
            while matches!(at(position), b' ' | b'\t') {
                position += 1;
            }
            let (_, end) = strtol(bytes, position);
            if end > position {
                position = end;
                temperature_set = true;
            }
        } else {
            while !matches!(at(position), b' ' | b'\t' | b';' | b'\r' | b'\n' | 0) {
                position += 1;
            }
        }
    }
    (position, temperature_set)
}

fn strtol(bytes: &[u8], start: usize) -> (i64, usize) {
    let at = |index: usize| bytes.get(index).copied().unwrap_or(0);
    let mut end = start;
    while matches!(at(end), b' ' | b'\t' | b'\n' | b'\r' | 11 | 12) {
        end += 1;
    }
    let negative = at(end) == b'-';
    if matches!(at(end), b'+' | b'-') {
        end += 1;
    }
    let digits = end;
    let mut value = 0_i64;
    while at(end).is_ascii_digit() {
        let digit = i64::from(at(end) - b'0');
        value = value.saturating_mul(10);
        value = if negative {
            value.saturating_sub(digit)
        } else {
            value.saturating_add(digit)
        };
        end += 1;
    }
    if end == digits {
        (0, start)
    } else {
        (value, end)
    }
}
