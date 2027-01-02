//! nanosvg path and basic-shape parsing (`nanosvg.h:1925-2590`).

use super::path_commands::{
    path_arc_to, path_cubic_short, path_cubic_to, path_hv_to, path_line_to, path_move_to,
    path_quad_short, path_quad_to,
};
use super::shapes::shape_from_attr;
use super::style::{Attr, UnitsCtx, atof, parse_attr, parse_number};
use super::xml::curve_bounds;
use super::{SvgPath, SvgShape};
use crate::geometry::{Point, Polyline};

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
    pub(super) fn cubic_to(&mut self, c1: [f32; 2], c2: [f32; 2], end: [f32; 2]) {
        if !self.points.is_empty() {
            self.add_point(c1[0], c1[1]);
            self.add_point(c2[0], c2[1]);
            self.add_point(end[0], end[1]);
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

struct PathState {
    current: (f32, f32),
    second: (f32, f32),
    init_point: bool,
}

fn apply_path_command(
    cmd: u8,
    slice: &[f32],
    state: &mut PathState,
    builder: &mut PathBuilder,
) -> u8 {
    let current = &mut state.current;
    let second = &mut state.second;
    let init_point = &mut state.init_point;
    match cmd {
        b'm' | b'M' => {
            path_move_to(current, builder, slice, cmd == b'm');
            *second = *current;
            *init_point = true;
            if cmd == b'm' { b'l' } else { b'L' }
        }
        b'l' | b'L' => {
            path_line_to(current, builder, slice, cmd == b'l');
            *second = *current;
            cmd
        }
        b'h' | b'H' => {
            path_hv_to(current, builder, slice[0], cmd == b'h', true);
            *second = *current;
            cmd
        }
        b'v' | b'V' => {
            path_hv_to(current, builder, slice[0], cmd == b'v', false);
            *second = *current;
            cmd
        }
        b'c' | b'C' => {
            path_cubic_to(current, second, builder, slice, cmd == b'c');
            cmd
        }
        b's' | b'S' => {
            path_cubic_short(current, second, builder, slice, cmd == b's');
            cmd
        }
        b'q' | b'Q' => {
            path_quad_to(current, second, builder, slice, cmd == b'q');
            cmd
        }
        b't' | b'T' => {
            path_quad_short(current, second, builder, slice, cmd == b't');
            cmd
        }
        b'a' | b'A' => {
            path_arc_to(current, builder, slice, cmd == b'a');
            *second = *current;
            cmd
        }
        _ => {
            if slice.len() >= 2 {
                *current = (slice[slice.len() - 2], slice[slice.len() - 1]);
                *second = *current;
            }
            cmd
        }
    }
}

fn close_subpath(
    builder: &mut PathBuilder,
    attr: &Attr,
    current: &mut (f32, f32),
    second: &mut (f32, f32),
) {
    if builder.points.is_empty() {
        return;
    }
    *current = (builder.points[0][0], builder.points[0][1]);
    *second = *current;
    builder.add_path(true, attr);
}

pub(super) fn append_dash(
    dashes: &mut Vec<Polyline>,
    dash: &mut Vec<Point>,
    prev: Point,
    intermediate: Point,
) {
    if dash.is_empty() {
        dashes.push(Polyline::new(vec![prev, intermediate]));
    } else {
        dash.push(prev);
        dash.push(intermediate);
        dashes.push(Polyline::new(std::mem::take(dash)));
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
                let mut state = PathState {
                    current,
                    second,
                    init_point,
                };
                cmd = apply_path_command(cmd, slice, &mut state, &mut builder);
                current = state.current;
                second = state.second;
                init_point = state.init_point;
                rargs = args_per_element(cmd);
                nargs = 0;
            }
            continue;
        }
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
            close_subpath(&mut builder, attr, &mut current, &mut second);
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
