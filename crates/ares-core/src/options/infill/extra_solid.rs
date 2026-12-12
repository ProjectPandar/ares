#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ExtraSolidInfills {
    entries: Vec<ExtraSolidEntry>,
}

#[derive(Clone, Debug, PartialEq)]
enum ExtraSolidEntry {
    Repeating { interval: usize, count: usize },
    ExplicitRange { start: usize, count: usize },
}

impl ExtraSolidInfills {
    // `check_layer_id_pattern` (`utils.cpp:2222-2303`) is a total
    // predicate: a token whose parsing fails never matches, and a
    // non-positive interval or count never matches.
    pub(crate) fn parse_raw(raw: &str) -> Self {
        let pattern = normalize_pattern(raw);
        if pattern.is_empty() {
            return Self::default();
        }
        if pattern.contains(',') {
            parse_list(&pattern)
        } else {
            parse_repeating(&pattern)
        }
    }

    pub(crate) fn matches_layer(&self, layer_index: usize) -> bool {
        let Some(layer_number) = layer_index.checked_add(1) else {
            return false;
        };
        self.entries.iter().any(|entry| match *entry {
            ExtraSolidEntry::Repeating { interval, count } => {
                layer_number >= interval && layer_number % interval < count
            }
            ExtraSolidEntry::ExplicitRange { start, count } => start
                .checked_add(count)
                .is_some_and(|end| layer_number >= start && layer_number < end),
        })
    }
}

fn normalize_pattern(raw: &str) -> String {
    let mut pattern = raw
        .chars()
        .filter(|ch| !matches!(ch, ' ' | '\t' | '\n' | '\r'))
        .collect::<String>();
    if matches!(pattern.as_bytes().first(), Some(b'"' | b'\'')) {
        pattern.remove(0);
    }
    if matches!(pattern.as_bytes().last(), Some(b'"' | b'\'')) {
        pattern.pop();
    }
    pattern
}

fn parse_list(pattern: &str) -> ExtraSolidInfills {
    let entries = pattern
        .split(',')
        .filter(|token| !token.is_empty())
        .filter_map(parse_explicit_token)
        .collect();
    ExtraSolidInfills { entries }
}

fn parse_repeating(pattern: &str) -> ExtraSolidInfills {
    let parsed = if pattern.contains('#') {
        parse_base_count(pattern)
    } else {
        parse_positive_int(pattern).map(|interval| (interval, 1))
    };
    let entries = parsed
        .filter(|(interval, count)| *interval > 0 && *count > 0)
        .map(|(interval, count)| ExtraSolidEntry::Repeating {
            interval: interval as usize,
            count: count as usize,
        })
        .into_iter()
        .collect();
    ExtraSolidInfills { entries }
}

fn parse_explicit_token(token: &str) -> Option<ExtraSolidEntry> {
    if token.contains('#') {
        let (start, count) = parse_base_count(token)?;
        (start > 0 && count > 0).then_some(ExtraSolidEntry::ExplicitRange {
            start: start as usize,
            count: count as usize,
        })
    } else {
        let start = parse_positive_int(token)?;
        (start > 0).then_some(ExtraSolidEntry::ExplicitRange {
            start: start as usize,
            count: 1,
        })
    }
}

fn parse_base_count(token: &str) -> Option<(i32, i32)> {
    let (base, count) = token.split_once('#')?;
    let base = parse_positive_int(base)?;
    let count = if count.is_empty() {
        1
    } else {
        parse_positive_int(count)?
    };
    Some((base, count))
}

// Mirrors `std::stoi` where it matters: an optional sign and at
// least one digit are required, parsing stops at the first
// non-digit, and a value outside the `int` range fails.
fn parse_positive_int(text: &str) -> Option<i32> {
    let digits = text
        .strip_prefix(['+', '-'])
        .map_or(text, |rest| if rest.is_empty() { text } else { rest });
    let negative = text.starts_with('-');
    let digit_end = digits
        .find(|ch: char| !ch.is_ascii_digit())
        .unwrap_or(digits.len());
    if digit_end == 0 {
        return None;
    }
    let magnitude: i64 = digits[..digit_end].parse().ok()?;
    let value = if negative { -magnitude } else { magnitude };
    i32::try_from(value).ok()
}
