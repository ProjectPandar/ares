enum NumberError {
    Missing,
    Deferred,
}

/// FilamentMixer.cpp:730–745: let the two f32 conversions settle before checking bounds.
pub(crate) fn range_error(wire: &str) -> Option<&'static str> {
    if wire.is_empty() {
        return None;
    }
    match endpoints(wire) {
        Err(NumberError::Missing) => {
            Some("expected two comma-separated floats, e.g. \"0.10,0.90\"")
        }
        Ok([a, b]) if !(0.0 < a && a < 1.0 && 0.0 < b && b < 1.0) => {
            Some("start and end ratios must be in (0, 1)")
        }
        _ => None,
    }
}

fn endpoints(wire: &str) -> Result<[f32; 2], NumberError> {
    let (a, rest) = endpoint(wire)?;
    let (b, _) = endpoint(rest.strip_prefix(',').ok_or(NumberError::Missing)?)?;
    Ok([a, b])
}

fn endpoint(wire: &str) -> Result<(f32, &str), NumberError> {
    let (token, rest) = decimal_prefix(wire)?;
    let value: f32 = token.parse().map_err(|_| NumberError::Deferred)?;
    if value.is_normal() || (value == 0.0 && zero_mantissa(token)) {
        Ok((value, rest))
    } else {
        Err(NumberError::Deferred)
    }
}

/// Position and ratio, with optional incoming and outgoing tangent overrides.
pub(crate) type GradientAnchor = ([f64; 2], [Option<f64>; 2]);

/// FilamentMixer.cpp:269–322. An empty result selects the linear fallback;
/// `None` means a coordinate is outside the supported numeric grammar.
pub(crate) fn parse_curve(wire: &str) -> Option<Vec<GradientAnchor>> {
    let mut anchors = Vec::new();
    for segment in wire.split('|') {
        let mut fields = segment.split(',');
        let x = fields.next().unwrap_or_default();
        let Some(y) = fields.next() else { continue };
        let tangents = match (fields.next(), fields.next(), fields.next()) {
            (None, None, None) => [""; 2],
            (Some(incoming), Some(outgoing), None) => [incoming, outgoing],
            _ => continue,
        };
        match [x, y].map(curve_number) {
            [Ok(x), Ok(y)] => anchors.push((
                [x.clamp(0.0, 1.0), y.clamp(0.1, 0.9)],
                tangents.map(|token| curve_number(token).ok()),
            )),
            [Err(NumberError::Missing), _] | [_, Err(NumberError::Missing)] => continue,
            _ => return None,
        }
    }
    if anchors.len() < 2 {
        anchors.clear();
    } else {
        anchors.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
    }
    Some(anchors)
}

pub(crate) fn invalid_curve(wire: &str) -> bool {
    !wire.is_empty() && parse_curve(wire).is_some_and(|anchors| anchors.is_empty())
}

fn curve_number(wire: &str) -> Result<f64, NumberError> {
    let (token, _) = decimal_prefix(wire)?;
    let value: f64 = token.parse().map_err(|_| NumberError::Deferred)?;
    if value.is_normal() || (value == 0.0 && zero_mantissa(token)) {
        Ok(value)
    } else {
        Err(NumberError::Deferred)
    }
}

fn decimal_prefix(wire: &str) -> Result<(&str, &str), NumberError> {
    let token = wire.trim_start_matches(|c| matches!(c, '\t'..='\r' | ' '));
    let magnitude = unsigned(token);
    let bytes = magnitude.as_bytes();
    if matches!(bytes, [b'0', b'x' | b'X', ..])
        || bytes
            .get(..3)
            .is_some_and(|p| p.eq_ignore_ascii_case(b"nan") || p.eq_ignore_ascii_case(b"inf"))
    {
        return Err(NumberError::Deferred);
    }

    let integral_end = after_digits(magnitude);
    let mut rest = integral_end;
    if let Some(fraction) = integral_end.strip_prefix('.') {
        rest = after_digits(fraction);
        if integral_end == magnitude && rest == fraction {
            return Err(NumberError::Missing);
        }
    } else if integral_end == magnitude {
        return Err(NumberError::Missing);
    }

    if let Some(exponent) = rest.strip_prefix(['e', 'E']) {
        let digits = unsigned(exponent);
        rest = after_digits(digits);
        if rest == digits {
            return Err(NumberError::Deferred);
        }
    }
    Ok((&token[..token.len() - rest.len()], rest))
}

fn unsigned(token: &str) -> &str {
    token.strip_prefix(['+', '-']).unwrap_or(token)
}

fn after_digits(token: &str) -> &str {
    token.trim_start_matches(|c: char| c.is_ascii_digit())
}

fn zero_mantissa(token: &str) -> bool {
    !token
        .bytes()
        .take_while(|&b| !matches!(b, b'e' | b'E'))
        .any(|b| matches!(b, b'1'..=b'9'))
}
