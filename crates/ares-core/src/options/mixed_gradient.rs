use crate::filament_mixer::{blend_color_multi, parse_hex};
use serde::Serialize;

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

/// `parse_range` (`FilamentBitmapUtils.cpp:243-258`): the stored start/end ratios, else the 0.10..0.90 fallback.
pub(crate) fn parse_range(range: &str) -> [f64; 2] {
    range
        .split_once(',')
        .and_then(|(start, end)| {
            Some([
                start.trim().parse::<f32>().ok()?,
                end.trim().parse::<f32>().ok()?,
            ])
        })
        .filter(|range| range.iter().all(|&value| value > 0.0 && value < 1.0))
        .map_or([0.1, 0.9], |range| range.map(f64::from))
}

/// `Curve` (`FilamentMixer.cpp:232-267,357-402`): PCHIP tangents and cubic Hermite sampling.
pub(crate) struct Curve {
    anchors: Vec<GradientAnchor>,
    tangents: Vec<f64>,
}

impl Curve {
    pub(crate) fn new(anchors: Vec<GradientAnchor>) -> Option<Self> {
        if anchors.is_empty() {
            return None;
        }
        let tangents = default_tangents(&anchors);
        Some(Self { anchors, tangents })
    }

    // FilamentMixer.cpp:357–402.
    pub(crate) fn sample(&self, t: f64) -> f64 {
        let [first_x, first_y] = self.anchors[0].0;
        if t <= first_x {
            return first_y;
        }
        let [last_x, last_y] = self.anchors.last().unwrap().0;
        if t >= last_x {
            return last_y;
        }

        let i = self.anchors[1..]
            .iter()
            .position(|&([x, _], _)| t <= x)
            .unwrap();
        let ([x0, y0], [_, outgoing]) = self.anchors[i];
        let ([x1, y1], [incoming, _]) = self.anchors[i + 1];
        let h = (x1 - x0).max(1e-12);
        let left = outgoing.unwrap_or(self.tangents[i]);
        let right = incoming.unwrap_or(self.tangents[i + 1]);
        let u = (t - x0) / h;
        let u2 = u * u;
        let u3 = u2 * u;
        let h00 = 2.0 * u3 - 3.0 * u2 + 1.0;
        let h10 = u3 - 2.0 * u2 + u;
        let h01 = -2.0 * u3 + 3.0 * u2;
        let h11 = u3 - u2;
        (h00 * y0 + h10 * h * left + h01 * y1 + h11 * h * right).clamp(0.1, 0.9)
    }
}

// FilamentMixer.cpp:232–267.
fn default_tangents(anchors: &[GradientAnchor]) -> Vec<f64> {
    let secants: Vec<_> = anchors
        .array_windows()
        .map(|&[([x0, y0], _), ([x1, y1], _)]| (y1 - y0) / (x1 - x0).max(1e-12))
        .collect();
    let mut tangents = Vec::with_capacity(anchors.len());
    tangents.push(secants[0]);
    tangents.extend(secants.array_windows().map(|&[a, b]| 0.5 * (a + b)));
    tangents.push(*secants.last().unwrap());

    for (i, slope) in secants.into_iter().enumerate() {
        if slope == 0.0 {
            tangents[i] = 0.0;
            tangents[i + 1] = 0.0;
        } else {
            let a = tangents[i] / slope;
            let b = tangents[i + 1] / slope;
            let sum = a * a + b * b;
            if sum > 9.0 {
                let scale = 3.0 / sum.sqrt();
                tangents[i] = scale * a * slope;
                tangents[i + 1] = scale * b * slope;
            }
        }
    }
    tangents
}

/// `Plater.cpp:4521-4529`: a parsed range shows the first component first when its start is
/// above its end; an empty or unparsable range keeps the stored order.
pub(crate) fn gradient_reversed(range: &str) -> bool {
    match endpoints(range) {
        Ok([start, end]) => start <= end,
        Err(_) => false,
    }
}

fn gradient_anchors(range: &str, curve: &str) -> Vec<GradientAnchor> {
    let parsed = parse_curve(curve).unwrap_or_default();
    if parsed.len() >= 2 {
        return parsed;
    }
    let [start, end] = parse_range(range);
    vec![([0.0, start], [None, None]), ([1.0, end], [None, None])]
}

/// The Publish dialog's gradient preview (`PublishSettingsDialog.cpp:630-641`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GradientPreview {
    pub anchors: Vec<[f64; 2]>,
    pub samples: Vec<f64>,
}

/// `makes_mixed_visual_spec`'s gradient sample set: `mixed_gradient_curve` fallback plus 257 samples.
pub fn mixed_gradient_preview(range: &str, curve: &str) -> GradientPreview {
    let anchors = gradient_anchors(range, curve);
    let output = anchors.iter().map(|anchor| anchor.0).collect();
    let sampled = Curve::new(anchors).expect("anchors contain at least two points");
    let samples = (0..=256)
        .map(|index| sampled.sample(f64::from(index) / 256.0))
        .collect();
    GradientPreview {
        anchors: output,
        samples,
    }
}

/// `mixed_gradient_ramp` (`FilamentBitmapUtils.cpp:215-284`): the vertical fade of a two-component
/// mixed gradient slot, ordered bottom-to-top (`ramp[0]` is the bottom, the last band the top).
/// An invalid component colour becomes `#D9D9D9`; any other slot returns an empty ramp.
pub fn mixed_gradient_ramp(
    gradient: bool,
    components: &[i32],
    colours: &[String],
    range: &str,
    curve: &str,
) -> Vec<String> {
    if !gradient || components.len() != 2 {
        return Vec::new();
    }
    let component_colour = |id: i32| {
        usize::try_from(id - 1)
            .ok()
            .and_then(|index| colours.get(index))
            .filter(|colour| parse_hex(colour).is_some())
            .cloned()
            .unwrap_or_else(|| "#D9D9D9".to_owned())
    };
    let first = component_colour(components[0]);
    let second = component_colour(components[1]);
    let anchors = gradient_anchors(range, curve);
    let sampled = Curve::new(anchors).expect("anchors contain at least two points");
    (0..64)
        .map(|index| {
            let t = (index as f64 + 0.5) / 64.0;
            let first_weight = (sampled.sample(t) * 10000.0).round() as i32;
            let second_weight = 10000 - first_weight;
            blend_color_multi(
                &[first.as_str(), second.as_str()],
                &[first_weight, second_weight],
            )
        })
        .collect()
}
