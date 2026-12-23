#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SmallAreaInfillFlowCompensation {
    model: Option<PchipModel>,
    bottom_supported: bool,
    internal_supported: bool,
    top_supported: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SmallAreaFlowError {
    Native(String),
    NonFiniteLength,
}

impl SmallAreaFlowError {
    pub(crate) fn message(&self) -> String {
        match self {
            Self::Native(message) => message.clone(),
            Self::NonFiniteLength => {
                "Small Area Flow Compensation: Non-finite extrusion length cannot be interpolated deterministically".to_owned()
            }
        }
    }
}

impl SmallAreaInfillFlowCompensation {
    pub(crate) const fn disabled() -> Self {
        Self {
            model: None,
            bottom_supported: false,
            internal_supported: false,
            top_supported: false,
        }
    }

    pub(crate) fn parse(
        entries: Vec<String>,
        bottom_supported: bool,
        internal_supported: bool,
        top_supported: bool,
    ) -> Result<Self, SmallAreaFlowError> {
        Ok(Self {
            model: Some(PchipModel::new(parse_points(entries)?)),
            bottom_supported,
            internal_supported,
            top_supported,
        })
    }

    pub(crate) fn multiplier_for_feature(
        &self,
        feature: &str,
        is_first_layer: bool,
        line_length_mm: f64,
    ) -> f64 {
        let supported = match feature {
            "Internal solid infill" => self.internal_supported,
            "Top surface" => self.top_supported,
            "Bottom surface" => false,
            _ => return 1.0,
        };
        if supported || (is_first_layer && self.bottom_supported) {
            self.model
                .as_ref()
                .map_or(1.0, |model| model.multiplier(line_length_mm))
        } else {
            1.0
        }
    }
}

impl Default for SmallAreaInfillFlowCompensation {
    fn default() -> Self {
        Self::disabled()
    }
}

fn parse_points(entries: Vec<String>) -> Result<Vec<(f64, f64)>, SmallAreaFlowError> {
    let mut points = Vec::new();
    for line in entries {
        let Some((first, rest)) = line.split_once(',') else {
            if line.is_empty() {
                continue;
            }
            let first = line.trim();
            if first.is_empty() {
                continue;
            }
            parse_stod(first).map_err(|()| parse_error(&line))?;
            continue;
        };
        let first = first.trim();
        if first.is_empty() {
            continue;
        }
        let length = parse_stod(first).map_err(|()| parse_error(&line))?;
        if rest.is_empty() {
            continue;
        }
        let second = rest.split_once(',').map_or(rest, |(second, _)| second);
        let factor = parse_stod(second).map_err(|()| parse_error(&line))?;
        points.push((length, factor));
    }
    validate_points(&points)?;
    if points.iter().any(|(length, _)| length.is_nan()) {
        return Err(SmallAreaFlowError::NonFiniteLength);
    }
    Ok(points)
}

fn parse_error(line: &str) -> SmallAreaFlowError {
    SmallAreaFlowError::Native(format!(
        "Small Area Flow Compensation: Error parsing data point in small area infill compensation model: {line}\n"
    ))
}

fn nearly_equal(a: f64, b: f64) -> bool {
    a.next_down() <= b && a.next_up() >= b
}

fn validate_points(points: &[(f64, f64)]) -> Result<(), SmallAreaFlowError> {
    if let Some((first, _)) = points.first()
        && !nearly_equal(*first, 0.0)
    {
        return Err(SmallAreaFlowError::Native(
            "Small Area Flow Compensation: First extrusion length for small area infill compensation model must be 0"
                .to_owned(),
        ));
    }
    for window in points.windows(2) {
        if nearly_equal(window[1].0, 0.0) {
            return Err(SmallAreaFlowError::Native(
                "Small Area Flow Compensation: Only the first extrusion length for small area infill compensation model can be 0"
                    .to_owned(),
            ));
        }
        if window[1].0 <= window[0].0 {
            return Err(SmallAreaFlowError::Native(
                "Small Area Flow Compensation: Extrusion lengths for subsequent points must be increasing"
                    .to_owned(),
            ));
        }
    }
    for window in points.windows(2) {
        if window[1].1 <= window[0].1 {
            return Err(SmallAreaFlowError::Native(
                "Small Area Flow Compensation: Flow compensation factors must strictly increase with extrusion length"
                    .to_owned(),
            ));
        }
    }
    if let Some((_, factor)) = points.last()
        && !nearly_equal(*factor, 1.0)
    {
        return Err(SmallAreaFlowError::Native(
            "Small Area Flow Compensation: Final compensation factor for small area infill flow compensation model must be 1.0"
                .to_owned(),
        ));
    }
    if points.len() < 2 {
        return Err(SmallAreaFlowError::Native(
            "Input vectors must have the same size and contain at least two points.".to_owned(),
        ));
    }
    Ok(())
}

fn is_c_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// C++ `std::stod` uses `strtod`: numeric prefix, hex floats, inf/nan, and
/// out-of-range (overflow or underflow to zero) exceptions.
fn parse_stod(text: &str) -> Result<f64, ()> {
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() && is_c_space(bytes[index]) {
        index += 1;
    }
    let start = index;
    if index >= bytes.len() {
        return Err(());
    }
    let negative = match bytes[index] {
        b'+' => {
            index += 1;
            false
        }
        b'-' => {
            index += 1;
            true
        }
        _ => false,
    };
    let rest = &text[index..];
    if rest.len() >= 3 && rest.as_bytes()[..3].eq_ignore_ascii_case(b"inf") {
        return Ok(if negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        });
    }
    if rest.len() >= 3 && rest.as_bytes()[..3].eq_ignore_ascii_case(b"nan") {
        return Ok(if negative { -f64::NAN } else { f64::NAN });
    }
    if index + 1 < bytes.len() && bytes[index] == b'0' && matches!(bytes[index + 1], b'x' | b'X') {
        return parse_hex_float(text, start, index + 2, negative);
    }
    let mut saw_digit = false;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        saw_digit = true;
        index += 1;
    }
    if index < bytes.len() && bytes[index] == b'.' {
        index += 1;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            saw_digit = true;
            index += 1;
        }
    }
    if !saw_digit {
        return Err(());
    }
    let mantissa_end = index;
    if index < bytes.len() && matches!(bytes[index], b'e' | b'E') {
        let mut exponent = index + 1;
        if exponent < bytes.len() && matches!(bytes[exponent], b'+' | b'-') {
            exponent += 1;
        }
        let digits = exponent;
        while exponent < bytes.len() && bytes[exponent].is_ascii_digit() {
            exponent += 1;
        }
        if exponent > digits {
            index = exponent;
        }
    }
    let token = &text[start..index];
    let value: f64 = token.parse().map_err(|_| ())?;
    if !value.is_finite() {
        return Err(());
    }
    if value == 0.0
        && text[start..mantissa_end]
            .bytes()
            .any(|byte| (b'1'..=b'9').contains(&byte))
    {
        return Err(());
    }
    Ok(value)
}

fn parse_hex_float(text: &str, start: usize, mut index: usize, negative: bool) -> Result<f64, ()> {
    let bytes = text.as_bytes();
    let mut value = 0.0_f64;
    let mut fractional = 0_i32;
    let mut saw_digit = false;
    let mut after_dot = false;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'.' && !after_dot {
            after_dot = true;
            index += 1;
            continue;
        }
        let digit = match byte {
            b'0'..=b'9' => byte - b'0',
            b'a'..=b'f' => byte - b'a' + 10,
            b'A'..=b'F' => byte - b'A' + 10,
            _ => break,
        };
        saw_digit = true;
        value = value * 16.0 + f64::from(digit);
        if after_dot {
            fractional += 4;
        }
        index += 1;
    }
    if !saw_digit {
        return parse_stod_decimal_prefix(text, start, index);
    }
    let mut exponent = 0_i32;
    if index < bytes.len() && matches!(bytes[index], b'p' | b'P') {
        let mut cursor = index + 1;
        let mut sign = 1_i32;
        if cursor < bytes.len() && matches!(bytes[cursor], b'+' | b'-') {
            if bytes[cursor] == b'-' {
                sign = -1;
            }
            cursor += 1;
        }
        let digits = cursor;
        let mut parsed = 0_i32;
        while cursor < bytes.len() && bytes[cursor].is_ascii_digit() {
            parsed = parsed
                .saturating_mul(10)
                .saturating_add(i32::from(bytes[cursor] - b'0'));
            cursor += 1;
        }
        if cursor > digits {
            exponent = sign.saturating_mul(parsed);
        }
    }
    let mut result = value * 2_f64.powi(exponent.saturating_sub(fractional));
    if !result.is_finite() {
        return Err(());
    }
    if result == 0.0 && value != 0.0 {
        return Err(());
    }
    if negative {
        result = -result;
    }
    Ok(result)
}

fn parse_stod_decimal_prefix(text: &str, start: usize, index: usize) -> Result<f64, ()> {
    // `0x` without hex digits falls back to strtod parsing the leading `0`.
    let token = &text[start..index.saturating_sub(1)];
    token.parse().map_err(|_| ())
}

#[derive(Clone, Debug, PartialEq)]
struct PchipModel {
    x: Vec<f64>,
    y: Vec<f64>,
    h: Vec<f64>,
    d: Vec<f64>,
}

impl PchipModel {
    fn new(points: Vec<(f64, f64)>) -> Self {
        let (x, y): (Vec<_>, Vec<_>) = points.into_iter().unzip();
        let mut h = Vec::with_capacity(x.len() - 1);
        let mut delta = Vec::with_capacity(x.len() - 1);
        for i in 0..x.len() - 1 {
            h.push(x[i + 1] - x[i]);
            delta.push((y[i + 1] - y[i]) / h[i]);
        }
        let mut d = vec![0.0; x.len()];
        d[0] = delta[0];
        d[x.len() - 1] = delta[delta.len() - 1];
        for i in 1..x.len() - 1 {
            if delta[i - 1] * delta[i] > 0.0 {
                let w1 = 2.0 * h[i] + h[i - 1];
                let w2 = h[i] + 2.0 * h[i - 1];
                d[i] = (w1 + w2) / (w1 / delta[i - 1] + w2 / delta[i]);
            }
        }
        Self { x, y, h, d }
    }

    fn multiplier(&self, line_length_mm: f64) -> f64 {
        if line_length_mm == 0.0 || line_length_mm > self.x[self.x.len() - 1] {
            return 1.0;
        }
        if line_length_mm <= self.x[0] {
            return self.y[0];
        }
        if line_length_mm >= self.x[self.x.len() - 1] {
            return self.y[self.y.len() - 1];
        }
        let i = self.x.partition_point(|x| *x < line_length_mm) - 1;
        let h = self.h[i];
        let t = (line_length_mm - self.x[i]) / h;
        let t2 = t * t;
        let t3 = t2 * t;
        let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
        let h10 = t3 - 2.0 * t2 + t;
        let h01 = -2.0 * t3 + 3.0 * t2;
        let h11 = t3 - t2;
        h00 * self.y[i] + h10 * h * self.d[i] + h01 * self.y[i + 1] + h11 * h * self.d[i + 1]
    }
}
