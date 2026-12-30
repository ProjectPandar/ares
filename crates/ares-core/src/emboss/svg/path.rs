//! nanosvg path and basic-shape parsing (`nanosvg.h:1925-2590`).

use super::path_commands::{
    path_arc_to, path_cubic_short, path_cubic_to, path_hv_to, path_line_to, path_move_to,
    path_quad_short, path_quad_to,
};
use super::shapes::shape_from_attr;
use super::style::{Attr, UnitsCtx, atof, parse_attr, parse_number};
use super::xml::curve_bounds;
use super::{SvgPath, SvgShape};

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

fn skip_separators(mut s: &str) -> &str {
    while let Some(byte) = s.as_bytes().first().copied() {
        if is_space(byte) || byte == b',' {
            s = &s[1..];
        } else {
            break;
        }
    }
    s
}

fn is_coordinate(s: &str) -> bool {
    let bytes = s.as_bytes();
    let index = usize::from(matches!(bytes.first(), Some(b'-' | b'+')));
    matches!(bytes.get(index), Some(byte) if byte.is_ascii_digit() || *byte == b'.')
}

/// `nsvg__getNextPathItem` (`nanosvg.h:1213-1229`).
pub(super) fn next_path_item(s: &str) -> (&str, &str) {
    let s = skip_separators(s);
    let Some(&first) = s.as_bytes().first() else {
        return ("", s);
    };
    if matches!(first, b'-' | b'+' | b'.') || first.is_ascii_digit() {
        let (number, rest) = parse_number(s);
        (number, rest)
    } else {
        (&s[..1], &s[1..])
    }
}

fn next_arc_flag(s: &str) -> (&str, &str) {
    let s = skip_separators(s);
    match s.as_bytes().first() {
        Some(b'0' | b'1') => (&s[..1], &s[1..]),
        _ => ("", s),
    }
}

fn args_per_element(cmd: u8) -> i32 {
    match cmd {
        b'v' | b'V' | b'h' | b'H' => 1,
        b'm' | b'M' | b'l' | b'L' | b't' | b'T' => 2,
        b'q' | b'Q' | b's' | b'S' => 4,
        b'c' | b'C' => 6,
        b'a' | b'A' => 7,
        b'z' | b'Z' => 0,
        _ => -1,
    }
}

pub(super) struct PathBuilder {
    pub(super) points: Vec<[f32; 2]>,
    pub(super) paths: Vec<SvgPath>,
}

impl PathBuilder {
    pub(super) fn new() -> Self {
        Self {
            points: Vec::new(),
            paths: Vec::new(),
        }
    }
    fn add_point(&mut self, x: f32, y: f32) {
        self.points.push([x, y]);
    }
    pub(super) fn move_to(&mut self, x: f32, y: f32) {
        if let Some(last) = self.points.last_mut() {
            *last = [x, y];
        } else {
            self.add_point(x, y);
        }
    }
    pub(super) fn line_to(&mut self, x: f32, y: f32) {
        if let Some(&[px, py]) = self.points.last() {
            let (dx, dy) = (x - px, y - py);
            self.add_point(px + dx / 3.0, py + dy / 3.0);
            self.add_point(x - dx / 3.0, y - dy / 3.0);
            self.add_point(x, y);
        }
    }
    pub(super) fn cubic_to(&mut self, cx1: f32, cy1: f32, cx2: f32, cy2: f32, x: f32, y: f32) {
        if !self.points.is_empty() {
            self.add_point(cx1, cy1);
            self.add_point(cx2, cy2);
            self.add_point(x, y);
        }
    }
    pub(super) fn add_path(&mut self, closed: bool, attr: &Attr) {
        if self.points.len() < 4 {
            return;
        }
        if closed {
            let first = self.points[0];
            self.line_to(first[0], first[1]);
        }
        if self.points.len() % 3 != 1 {
            return;
        }
        let mut pts = Vec::with_capacity(self.points.len());
        for &[x, y] in &self.points {
            let (tx, ty) = attr.xform.point(x, y);
            pts.push([tx, ty]);
        }
        let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        let mut index = 0;
        while index + 3 < pts.len() {
            let curve = [
                pts[index][0],
                pts[index][1],
                pts[index + 1][0],
                pts[index + 1][1],
                pts[index + 2][0],
                pts[index + 2][1],
                pts[index + 3][0],
                pts[index + 3][1],
            ];
            let b = curve_bounds(&curve);
            if index == 0 {
                bounds = b;
            } else {
                bounds[0] = bounds[0].min(b[0]);
                bounds[1] = bounds[1].min(b[1]);
                bounds[2] = bounds[2].max(b[2]);
                bounds[3] = bounds[3].max(b[3]);
            }
            index += 3;
        }
        self.paths.insert(
            0,
            SvgPath {
                pts,
                closed,
                bounds,
            },
        );
        self.points.clear();
    }
}

fn parse_path_data(attr: &Attr, data: &str) -> Option<SvgShape> {
    let mut builder = PathBuilder::new();
    let mut rest = data;
    let mut cmd = 0u8;
    let mut args = [0.0_f32; 10];
    let mut nargs = 0usize;
    let mut rargs = 0i32;
    let mut init_point = false;
    let mut closed = false;
    let mut current = (0.0_f32, 0.0_f32);
    let mut second = (0.0_f32, 0.0_f32);
    while !rest.is_empty() {
        let (item, next) = if matches!(cmd, b'A' | b'a') && matches!(nargs, 3 | 4) {
            next_arc_flag(rest)
        } else {
            ("", rest)
        };
        let (item, next) = if item.is_empty() {
            next_path_item(next)
        } else {
            (item, next)
        };
        rest = next;
        if item.is_empty() {
            break;
        }
        if cmd != 0 && is_coordinate(item) {
            if nargs < 10 {
                args[nargs] = atof(item);
                nargs += 1;
            }
            if nargs >= rargs as usize {
                let slice = &args[..(rargs as usize).min(10)];
                match cmd {
                    b'm' | b'M' => {
                        path_move_to(&mut current, &mut builder, slice, cmd == b'm');
                        cmd = if cmd == b'm' { b'l' } else { b'L' };
                        rargs = args_per_element(cmd);
                        second = current;
                        init_point = true;
                    }
                    b'l' | b'L' => {
                        path_line_to(&mut current, &mut builder, slice, cmd == b'l');
                        second = current;
                    }
                    b'h' | b'H' => {
                        path_hv_to(&mut current, &mut builder, slice[0], cmd == b'h', true);
                        second = current;
                    }
                    b'v' | b'V' => {
                        path_hv_to(&mut current, &mut builder, slice[0], cmd == b'v', false);
                        second = current;
                    }
                    b'c' | b'C' => {
                        path_cubic_to(&mut current, &mut second, &mut builder, slice, cmd == b'c')
                    }
                    b's' | b'S' => path_cubic_short(
                        &mut current,
                        &mut second,
                        &mut builder,
                        slice,
                        cmd == b's',
                    ),
                    b'q' | b'Q' => {
                        path_quad_to(&mut current, &mut second, &mut builder, slice, cmd == b'q')
                    }
                    b't' | b'T' => {
                        path_quad_short(&mut current, &mut second, &mut builder, slice, cmd == b't')
                    }
                    b'a' | b'A' => {
                        path_arc_to(&mut current, &mut builder, slice, cmd == b'a');
                        second = current;
                    }
                    _ => {
                        if nargs >= 2 {
                            current = (args[nargs - 2], args[nargs - 1]);
                            second = current;
                        }
                    }
                }
                nargs = 0;
            }
        } else {
            cmd = item.as_bytes()[0];
            if matches!(cmd, b'M' | b'm') {
                if !builder.points.is_empty() {
                    builder.add_path(closed, attr);
                }
                builder.points.clear();
                closed = false;
                nargs = 0;
            } else if !init_point {
                cmd = 0;
            }
            if matches!(cmd, b'Z' | b'z') {
                closed = true;
                if !builder.points.is_empty() {
                    current = (builder.points[0][0], builder.points[0][1]);
                    second = current;
                    builder.add_path(closed, attr);
                }
                builder.points.clear();
                builder.move_to(current.0, current.1);
                closed = false;
                nargs = 0;
            }
            rargs = args_per_element(cmd);
            if rargs == -1 {
                cmd = 0;
                rargs = 0;
            }
        }
    }
    if !builder.points.is_empty() {
        builder.add_path(closed, attr);
    }
    shape_from_attr(attr, builder.paths)
}

pub(super) fn parse_path(
    attr: &mut Attr,
    attributes: &[(String, String)],
    ctx: UnitsCtx,
) -> Option<SvgShape> {
    let mut data = None;
    for (name, value) in attributes {
        if name == "d" {
            data = Some(value.as_str());
        } else {
            parse_attr(attr, name, value, ctx);
        }
    }
    data.and_then(|data| parse_path_data(attr, data))
}
