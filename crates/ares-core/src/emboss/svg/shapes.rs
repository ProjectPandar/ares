//! nanosvg basic shape elements (`nanosvg.h:2411-2590`).

use super::path::{PathBuilder, next_path_item};
use super::style::{Attr, UnitsCtx, atof, parse_attr, parse_coordinate};
use super::{SvgPaint, SvgPath, SvgShape};

const KAPPA90: f32 = 0.552_284_75;

pub(super) fn shape_from_attr(attr: &Attr, paths: Vec<SvgPath>) -> Option<SvgShape> {
    let first = paths.first()?;
    let mut bounds = first.bounds;
    for path in &paths[1..] {
        bounds[0] = bounds[0].min(path.bounds[0]);
        bounds[1] = bounds[1].min(path.bounds[1]);
        bounds[2] = bounds[2].max(path.bounds[2]);
        bounds[3] = bounds[3].max(path.bounds[3]);
    }
    let scale = attr.xform.average_scale();
    let fill = match attr.has_fill {
        0 => SvgPaint::NONE,
        1 => SvgPaint::COLOR,
        _ => SvgPaint::UNDEFINED,
    };
    let stroke = match attr.has_stroke {
        0 => SvgPaint::NONE,
        1 => SvgPaint::COLOR,
        _ => SvgPaint::UNDEFINED,
    };
    Some(SvgShape {
        id: attr.id.clone(),
        fill,
        stroke,
        opacity: attr.opacity,
        stroke_width: attr.stroke_width * scale,
        stroke_dash_offset: attr.stroke_dash_offset * scale,
        stroke_dash_array: attr
            .stroke_dash_array
            .iter()
            .map(|dash| dash * scale)
            .collect(),
        stroke_line_join: attr.stroke_line_join,
        stroke_line_cap: attr.stroke_line_cap,
        miter_limit: attr.miter_limit,
        fill_rule: attr.fill_rule,
        visible: attr.visible,
        bounds,
        fill_gradient: attr.fill_gradient.clone(),
        stroke_gradient: attr.stroke_gradient.clone(),
        paths,
    })
}

pub(super) fn parse_rect(
    attr: &mut Attr,
    attributes: &[(String, String)],
    ctx: UnitsCtx,
) -> Option<SvgShape> {
    let (mut x, mut y, mut w, mut h, mut rx, mut ry) = (0.0, 0.0, 0.0, 0.0, -1.0_f32, -1.0_f32);
    for (name, value) in attributes {
        if parse_attr(attr, name, value, ctx) {
            continue;
        }
        match name.as_str() {
            "x" => x = parse_coordinate(ctx, value, ctx.orig_x, ctx.width),
            "y" => y = parse_coordinate(ctx, value, ctx.orig_y, ctx.height),
            "width" => w = parse_coordinate(ctx, value, 0.0, ctx.width),
            "height" => h = parse_coordinate(ctx, value, 0.0, ctx.height),
            "rx" => rx = parse_coordinate(ctx, value, 0.0, ctx.width).abs(),
            "ry" => ry = parse_coordinate(ctx, value, 0.0, ctx.height).abs(),
            _ => {}
        }
    }
    if rx < 0.0 && ry > 0.0 {
        rx = ry;
    }
    if ry < 0.0 && rx > 0.0 {
        ry = rx;
    }
    rx = rx.max(0.0).min(w / 2.0);
    ry = ry.max(0.0).min(h / 2.0);
    if w == 0.0 || h == 0.0 {
        return None;
    }
    let mut builder = PathBuilder::new();
    if rx < 0.00001 || ry < 0.0001 {
        builder.move_to(x, y);
        builder.line_to(x + w, y);
        builder.line_to(x + w, y + h);
        builder.line_to(x, y + h);
    } else {
        builder.move_to(x + rx, y);
        builder.line_to(x + w - rx, y);
        builder.cubic_to(
            x + w - rx * (1.0 - KAPPA90),
            y,
            x + w,
            y + ry * (1.0 - KAPPA90),
            x + w,
            y + ry,
        );
        builder.line_to(x + w, y + h - ry);
        builder.cubic_to(
            x + w,
            y + h - ry * (1.0 - KAPPA90),
            x + w - rx * (1.0 - KAPPA90),
            y + h,
            x + w - rx,
            y + h,
        );
        builder.line_to(x + rx, y + h);
        builder.cubic_to(
            x + rx * (1.0 - KAPPA90),
            y + h,
            x,
            y + h - ry * (1.0 - KAPPA90),
            x,
            y + h - ry,
        );
        builder.line_to(x, y + ry);
        builder.cubic_to(
            x,
            y + ry * (1.0 - KAPPA90),
            x + rx * (1.0 - KAPPA90),
            y,
            x + rx,
            y,
        );
    }
    builder.add_path(true, attr);
    shape_from_attr(attr, builder.paths)
}

pub(super) fn parse_ellipse_like(
    attr: &mut Attr,
    attributes: &[(String, String)],
    ctx: UnitsCtx,
    circle: bool,
) -> Option<SvgShape> {
    let (mut cx, mut cy, mut rx, mut ry) = (0.0, 0.0, 0.0, 0.0);
    for (name, value) in attributes {
        if parse_attr(attr, name, value, ctx) {
            continue;
        }
        match name.as_str() {
            "cx" => cx = parse_coordinate(ctx, value, ctx.orig_x, ctx.width),
            "cy" => cy = parse_coordinate(ctx, value, ctx.orig_y, ctx.height),
            "r" if circle => {
                let r = parse_coordinate(ctx, value, 0.0, ctx.actual_length()).abs();
                rx = r;
                ry = r;
            }
            "rx" => rx = parse_coordinate(ctx, value, 0.0, ctx.width).abs(),
            "ry" => ry = parse_coordinate(ctx, value, 0.0, ctx.height).abs(),
            _ => {}
        }
    }
    if rx <= 0.0 || ry <= 0.0 {
        return None;
    }
    let mut builder = PathBuilder::new();
    builder.move_to(cx + rx, cy);
    builder.cubic_to(
        cx + rx,
        cy + ry * KAPPA90,
        cx + rx * KAPPA90,
        cy + ry,
        cx,
        cy + ry,
    );
    builder.cubic_to(
        cx - rx * KAPPA90,
        cy + ry,
        cx - rx,
        cy + ry * KAPPA90,
        cx - rx,
        cy,
    );
    builder.cubic_to(
        cx - rx,
        cy - ry * KAPPA90,
        cx - rx * KAPPA90,
        cy - ry,
        cx,
        cy - ry,
    );
    builder.cubic_to(
        cx + rx * KAPPA90,
        cy - ry,
        cx + rx,
        cy - ry * KAPPA90,
        cx + rx,
        cy,
    );
    builder.add_path(true, attr);
    shape_from_attr(attr, builder.paths)
}

pub(super) fn parse_line(
    attr: &mut Attr,
    attributes: &[(String, String)],
    ctx: UnitsCtx,
) -> Option<SvgShape> {
    let (mut x1, mut y1, mut x2, mut y2) = (0.0, 0.0, 0.0, 0.0);
    for (name, value) in attributes {
        if parse_attr(attr, name, value, ctx) {
            continue;
        }
        match name.as_str() {
            "x1" => x1 = parse_coordinate(ctx, value, ctx.orig_x, ctx.width),
            "y1" => y1 = parse_coordinate(ctx, value, ctx.orig_y, ctx.height),
            "x2" => x2 = parse_coordinate(ctx, value, ctx.orig_x, ctx.width),
            "y2" => y2 = parse_coordinate(ctx, value, ctx.orig_y, ctx.height),
            _ => {}
        }
    }
    let mut builder = PathBuilder::new();
    builder.move_to(x1, y1);
    builder.line_to(x2, y2);
    builder.add_path(false, attr);
    shape_from_attr(attr, builder.paths)
}

pub(super) fn parse_poly(
    attr: &mut Attr,
    attributes: &[(String, String)],
    ctx: UnitsCtx,
    close: bool,
) -> Option<SvgShape> {
    let mut builder = PathBuilder::new();
    for (name, value) in attributes {
        if parse_attr(attr, name, value, ctx) {
            continue;
        }
        if name == "points" {
            let mut rest = value.as_str();
            let mut pair = [0.0_f32; 2];
            let mut count = 0;
            while !rest.is_empty() {
                let (item, next) = next_path_item(rest);
                rest = next;
                if item.is_empty() {
                    break;
                }
                pair[count] = atof(item);
                count += 1;
                if count >= 2 {
                    if builder.points.is_empty() {
                        builder.move_to(pair[0], pair[1]);
                    } else {
                        builder.line_to(pair[0], pair[1]);
                    }
                    count = 0;
                }
            }
        }
    }
    builder.add_path(close, attr);
    shape_from_attr(attr, builder.paths)
}
