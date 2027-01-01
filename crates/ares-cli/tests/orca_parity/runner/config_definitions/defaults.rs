//! Type-aware comparison of the probe's serialized default with Ares' deserialize-compatible default.
fn unescape_c(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('0') => out.push('\0'),
            Some(other) => out.push(other),
            None => out.push('\\'),
        }
    }
    out
}

fn unquote(text: &str) -> String {
    let trimmed = text.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        unescape_c(&trimmed[1..trimmed.len() - 1])
    } else {
        unescape_c(trimmed)
    }
}

fn c_string_list(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut escaped = false;
    for ch in text.chars() {
        if quoted {
            current.push(ch);
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                quoted = false;
            }
        } else if ch == '"' {
            quoted = true;
            current.push(ch);
        } else if ch == ';' {
            parts.push(unquote(&current));
            current.clear();
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() || !parts.is_empty() {
        parts.push(unquote(&current));
    }
    parts
}

fn tokens(text: &str) -> Vec<&str> {
    text.split(',').map(str::trim).collect()
}

fn bool_token(token: &str) -> &str {
    match token {
        "0" | "false" => "false",
        "1" | "true" => "true",
        other => other,
    }
}

fn percent_token(token: &str) -> &str {
    token.strip_suffix('%').unwrap_or(token)
}

pub(super) fn float_tokens(text: &str) -> Option<Vec<Option<f64>>> {
    tokens(text)
        .into_iter()
        .map(|token| {
            if token == "nil" {
                Some(None)
            } else {
                token.parse().ok().map(Some)
            }
        })
        .collect()
}

fn int_tokens(text: &str) -> Option<Vec<Option<i64>>> {
    tokens(text)
        .into_iter()
        .map(|token| {
            if token == "nil" {
                Some(None)
            } else {
                token.parse().ok().map(Some)
            }
        })
        .collect()
}

pub(super) fn defaults_match(kind: i64, original: &str, ares: &str) -> bool {
    match kind {
        8 => bool_token(original) == bool_token(ares),
        16392 => {
            tokens(original)
                .into_iter()
                .map(bool_token)
                .collect::<Vec<_>>()
                == tokens(ares).into_iter().map(bool_token).collect::<Vec<_>>()
        }
        4 | 16388 => {
            tokens(original)
                .into_iter()
                .map(percent_token)
                .collect::<Vec<_>>()
                == tokens(ares)
                    .into_iter()
                    .map(percent_token)
                    .collect::<Vec<_>>()
        }
        1 | 16385 => {
            float_tokens(original).is_some() && float_tokens(original) == float_tokens(ares)
        }
        2 | 16386 => int_tokens(original).is_some() && int_tokens(original) == int_tokens(ares),
        3 => unquote(original) == ares,
        16387 => c_string_list(original).concat() == ares,
        6 => original.replace(',', "x") == ares,
        _ => original == ares,
    }
}
