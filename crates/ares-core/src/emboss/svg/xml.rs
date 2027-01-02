//! nanosvg lenient XML tokenizer and cubic bounds (`nanosvg.h:241-460,560-615`).

use super::parse::Parser;

/// `NSVG_XML_MAX_ATTRIBS = 256` pointer entries, two per pair, `nattr < 253`: 127 pairs.
const MAX_ELEMENT_ATTRIBUTES: usize = 127;

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

fn parse_element(raw: &[u8], parser: &mut Parser) {
    let mut index = 0;
    while index < raw.len() && is_space(raw[index]) {
        index += 1;
    }
    if index >= raw.len() || matches!(raw[index], b'?' | b'!') {
        return;
    }
    let closing = raw[index] == b'/';
    if closing {
        index += 1;
    }
    let name_start = index;
    while index < raw.len() && !is_space(raw[index]) {
        index += 1;
    }
    let name = String::from_utf8_lossy(&raw[name_start..index]).into_owned();
    if closing {
        parser.end_element(&name);
        return;
    }
    let mut attributes = Vec::new();
    let mut self_closing = false;
    while index < raw.len() && attributes.len() < MAX_ELEMENT_ATTRIBUTES {
        while index < raw.len() && is_space(raw[index]) {
            index += 1;
        }
        if index >= raw.len() {
            break;
        }
        if raw[index] == b'/' {
            self_closing = true;
            break;
        }
        let attr_start = index;
        while index < raw.len() && !is_space(raw[index]) && raw[index] != b'=' {
            index += 1;
        }
        let attr_name = String::from_utf8_lossy(&raw[attr_start..index]).into_owned();
        while index < raw.len() && raw[index] != b'"' && raw[index] != b'\'' {
            index += 1;
        }
        if index >= raw.len() {
            break;
        }
        let quote = raw[index];
        index += 1;
        let value_start = index;
        while index < raw.len() && raw[index] != quote {
            index += 1;
        }
        let value = String::from_utf8_lossy(&raw[value_start..index]).into_owned();
        if index < raw.len() {
            index += 1;
        }
        if !attr_name.is_empty() {
            attributes.push((attr_name, value));
        }
    }
    parser.start_element(&name, &attributes);
    if self_closing {
        parser.end_element(&name);
    }
}

pub(super) fn parse_xml(input: &str, parser: &mut Parser) {
    let bytes = input.as_bytes();
    let mut index = 0;
    let mut in_tag = false;
    let mut tag_start = 0;
    while index < bytes.len() {
        if bytes[index] == b'<' && !in_tag {
            in_tag = true;
            tag_start = index + 1;
        } else if bytes[index] == b'>' && in_tag {
            parse_element(&bytes[tag_start..index], parser);
            in_tag = false;
        }
        index += 1;
    }
}

fn curve_roots(a: f64, b: f64, c: f64) -> Vec<f64> {
    const EPSILON: f64 = 1e-12;
    if a.abs() < EPSILON {
        if b.abs() <= EPSILON {
            return Vec::new();
        }
        let t = -c / b;
        return (t > EPSILON && t < 1.0 - EPSILON)
            .then_some(t)
            .into_iter()
            .collect();
    }
    let b2ac = b * b - 4.0 * c * a;
    if b2ac <= EPSILON {
        return Vec::new();
    }
    let root = b2ac.sqrt();
    [(-b + root) / (2.0 * a), (-b - root) / (2.0 * a)]
        .into_iter()
        .filter(|t| *t > EPSILON && *t < 1.0 - EPSILON)
        .collect()
}

/// `nsvg__curveBounds` (`nanosvg.h:566-615`).
pub(super) fn curve_bounds(curve: &[f32; 8]) -> [f32; 4] {
    let v0 = [curve[0], curve[1]];
    let v1 = [curve[2], curve[3]];
    let v2 = [curve[4], curve[5]];
    let v3 = [curve[6], curve[7]];
    let mut bounds = [
        v0[0].min(v3[0]),
        v0[1].min(v3[1]),
        v0[0].max(v3[0]),
        v0[1].max(v3[1]),
    ];
    let inside = |p: [f32; 2]| {
        p[0] >= bounds[0] && p[0] <= bounds[2] && p[1] >= bounds[1] && p[1] <= bounds[3]
    };
    if inside(v1) && inside(v2) {
        return bounds;
    }
    for axis in 0..2 {
        let p0 = f64::from(v0[axis]);
        let p1 = f64::from(v1[axis]);
        let p2 = f64::from(v2[axis]);
        let p3 = f64::from(v3[axis]);
        let a = -3.0 * p0 + 9.0 * p1 - 9.0 * p2 + 3.0 * p3;
        let b = 6.0 * p0 - 12.0 * p1 + 6.0 * p2;
        let c = 3.0 * p1 - 3.0 * p0;
        let roots = curve_roots(a, b, c);
        for root in &roots {
            let t = *root;
            let it = 1.0 - t;
            let value = (it * it * it * p0
                + 3.0 * it * it * t * p1
                + 3.0 * it * t * t * p2
                + t * t * t * p3) as f32;
            bounds[axis] = bounds[axis].min(value);
            bounds[axis + 2] = bounds[axis + 2].max(value);
        }
    }
    bounds
}
