//! nanosvg 2D affine transforms (`nanosvg.h:460-552,1547-1694`).

use super::style::{atof, parse_number};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Transform(pub [f32; 6]);

impl Transform {
    pub const IDENTITY: Self = Self([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    pub fn translation(tx: f32, ty: f32) -> Self {
        Self([1.0, 0.0, 0.0, 1.0, tx, ty])
    }
    pub fn scale(sx: f32, sy: f32) -> Self {
        Self([sx, 0.0, 0.0, sy, 0.0, 0.0])
    }
    pub fn skew_x(a: f32) -> Self {
        Self([1.0, 0.0, a.tan(), 1.0, 0.0, 0.0])
    }
    pub fn skew_y(a: f32) -> Self {
        Self([1.0, a.tan(), 0.0, 1.0, 0.0, 0.0])
    }
    pub fn rotation(a: f32) -> Self {
        let (sn, cs) = a.sin_cos();
        Self([cs, sn, -sn, cs, 0.0, 0.0])
    }
    /// `nsvg__xformMultiply(t, s)`: `t = t * s` in row-vector order.
    pub fn multiply(&mut self, s: &Self) {
        let t = self.0;
        let s = s.0;
        self.0[0] = t[0] * s[0] + t[1] * s[2];
        self.0[2] = t[2] * s[0] + t[3] * s[2];
        self.0[4] = t[4] * s[0] + t[5] * s[2] + s[4];
        self.0[1] = t[0] * s[1] + t[1] * s[3];
        self.0[3] = t[2] * s[1] + t[3] * s[3];
        self.0[5] = t[4] * s[1] + t[5] * s[3] + s[5];
    }
    pub fn premultiply(&mut self, s: &Self) {
        let mut result = *s;
        result.multiply(self);
        *self = result;
    }
    pub fn point(&self, x: f32, y: f32) -> (f32, f32) {
        let t = self.0;
        (x * t[0] + y * t[2] + t[4], x * t[1] + y * t[3] + t[5])
    }
    pub fn vec(&self, x: f32, y: f32) -> (f32, f32) {
        let t = self.0;
        (x * t[0] + y * t[2], x * t[1] + y * t[3])
    }
    pub fn average_scale(&self) -> f32 {
        let t = self.0;
        let sx = (t[0] * t[0] + t[2] * t[2]).sqrt();
        let sy = (t[1] * t[1] + t[3] * t[3]).sqrt();
        (sx + sy) * 0.5
    }
}

fn transform_args(value: &str, max: usize) -> (usize, Vec<f32>) {
    let Some(open) = value.find('(') else {
        return (1, Vec::new());
    };
    let Some(close_rel) = value[open + 1..].find(')') else {
        return (1, Vec::new());
    };
    let close = open + 1 + close_rel;
    let mut args = Vec::new();
    let mut rest = &value[open + 1..close];
    while !rest.is_empty() {
        let bytes = rest.as_bytes();
        if matches!(bytes[0], b'-' | b'+' | b'.') || bytes[0].is_ascii_digit() {
            if args.len() >= max {
                return (0, Vec::new());
            }
            let (number, next) = parse_number(rest);
            args.push(atof(number));
            rest = next;
        } else {
            rest = &rest[1..];
        }
    }
    (close, args)
}

pub(super) fn parse_transform(value: &str) -> Transform {
    let mut xform = Transform::IDENTITY;
    let mut rest = value;
    while !rest.is_empty() {
        let (len, t) = if rest.starts_with("matrix") {
            let (len, args) = transform_args(rest, 6);
            if args.len() == 6 {
                (
                    len,
                    Some(Transform([
                        args[0], args[1], args[2], args[3], args[4], args[5],
                    ])),
                )
            } else {
                (len, None)
            }
        } else if rest.starts_with("translate") {
            let (len, mut args) = transform_args(rest, 2);
            if args.len() == 1 {
                args.push(0.0);
            }
            (
                len,
                (args.len() >= 2).then(|| Transform::translation(args[0], args[1])),
            )
        } else if rest.starts_with("scale") {
            let (len, mut args) = transform_args(rest, 2);
            if args.len() == 1 {
                args.push(args[0]);
            }
            (
                len,
                (args.len() >= 2).then(|| Transform::scale(args[0], args[1])),
            )
        } else if rest.starts_with("rotate") {
            let (len, mut args) = transform_args(rest, 3);
            if args.len() == 1 {
                args.extend([0.0, 0.0]);
            }
            let t = if args.len() >= 3 {
                let mut m = Transform::IDENTITY;
                if args.len() > 1 {
                    m.multiply(&Transform::translation(-args[1], -args[2]));
                }
                m.multiply(&Transform::rotation(args[0] / 180.0 * std::f32::consts::PI));
                if args.len() > 1 {
                    m.multiply(&Transform::translation(args[1], args[2]));
                }
                Some(m)
            } else {
                None
            };
            (len, t)
        } else if rest.starts_with("skewX") {
            let (len, args) = transform_args(rest, 1);
            (
                len,
                args.first()
                    .map(|a| Transform::skew_x(a / 180.0 * std::f32::consts::PI)),
            )
        } else if rest.starts_with("skewY") {
            let (len, args) = transform_args(rest, 1);
            (
                len,
                args.first()
                    .map(|a| Transform::skew_y(a / 180.0 * std::f32::consts::PI)),
            )
        } else {
            rest = &rest[1..];
            continue;
        };
        if len != 0 {
            rest = &rest[len.min(rest.len())..];
            if let Some(t) = t {
                xform.premultiply(&t);
            }
        } else {
            rest = &rest[1..];
        }
    }
    xform
}
