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
            let first = trim_c_space(&line);
            if first.is_empty() {
                continue;
            }
            crate::stod::parse_stod(first).ok_or_else(|| parse_error(&line))?;
            continue;
        };
        let first = trim_c_space(first);
        if first.is_empty() {
            continue;
        }
        let length = crate::stod::parse_stod(first).ok_or_else(|| parse_error(&line))?;
        if rest.is_empty() {
            continue;
        }
        let second = rest.split_once(',').map_or(rest, |(second, _)| second);
        if second.is_empty() {
            continue;
        }
        let factor = crate::stod::parse_stod(second).ok_or_else(|| parse_error(&line))?;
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

fn is_c_space(character: char) -> bool {
    matches!(
        character,
        ' ' | '\t' | '\n' | '\r' | '\u{000b}' | '\u{000c}'
    )
}

fn trim_c_space(text: &str) -> &str {
    text.trim_matches(is_c_space)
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
