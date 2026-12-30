//! Lenient nanosvg XML parser and document state (`nanosvg.h:241-460, 617-1090, 2592-3034`).

use super::gradient::Gradient;
use super::path::parse_path;
use super::shapes::{parse_ellipse_like, parse_line, parse_poly, parse_rect};
use super::style::{
    Attr, UnitsCtx, atof, parse_attr, parse_attribs, parse_coordinate, parse_number,
};
use super::xml::parse_xml;
use super::{SvgImage, SvgPaintType, SvgShape};

pub(super) const MAX_ATTR: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AlignType {
    None,
    Meet,
    Slice,
}

pub(super) struct Parser {
    pub(super) attrs: Vec<Attr>,
    pub(super) image: SvgImage,
    pub(super) gradients: Vec<Gradient>,
    view_minx: f32,
    view_miny: f32,
    view_width: f32,
    view_height: f32,
    align_x: u8,
    align_y: u8,
    align_type: AlignType,
    dpi: f32,
    defs: bool,
}

impl Parser {
    fn new() -> Self {
        Self {
            attrs: vec![Attr::default()],
            image: SvgImage::default(),
            gradients: Vec::new(),
            view_minx: 0.0,
            view_miny: 0.0,
            view_width: 0.0,
            view_height: 0.0,
            align_x: 0,
            align_y: 0,
            align_type: AlignType::None,
            dpi: 96.0,
            defs: false,
        }
    }
    pub(super) fn attr(&mut self) -> &mut Attr {
        self.attrs.last_mut().unwrap()
    }
    pub(super) fn ctx(&self) -> UnitsCtx {
        UnitsCtx {
            orig_x: self.view_minx,
            orig_y: self.view_miny,
            width: self.view_width,
            height: self.view_height,
            font_size: self.attrs.last().map_or(0.0, |attr| attr.font_size),
            dpi: self.dpi,
        }
    }
    fn push_attr(&mut self) {
        if self.attrs.len() < MAX_ATTR {
            let next = self.attrs.last().cloned().unwrap_or_default();
            self.attrs.push(next);
        }
    }
    fn pop_attr(&mut self) {
        if self.attrs.len() > 1 {
            self.attrs.pop();
        }
    }
    fn push_shape(&mut self, shape: Option<SvgShape>) {
        if let Some(shape) = shape {
            self.image.shapes.push(shape);
        }
    }
    pub(super) fn start_element(&mut self, name: &str, attributes: &[(String, String)]) {
        if self.defs {
            match name {
                "linearGradient" => self.parse_gradient(attributes, SvgPaintType::LinearGradient),
                "radialGradient" => self.parse_gradient(attributes, SvgPaintType::RadialGradient),
                "stop" => self.parse_stop(attributes),
                _ => {}
            }
            return;
        }
        match name {
            "g" => {
                self.push_attr();
                let ctx = self.ctx();
                parse_attribs(self.attr(), attributes, ctx);
            }
            "path" => {
                self.push_attr();
                let ctx = self.ctx();
                let shape = parse_path(self.attr(), attributes, ctx);
                self.push_shape(shape);
                self.pop_attr();
            }
            "rect" => {
                self.push_attr();
                let ctx = self.ctx();
                let shape = parse_rect(self.attr(), attributes, ctx);
                self.push_shape(shape);
                self.pop_attr();
            }
            "circle" | "ellipse" => {
                self.push_attr();
                let ctx = self.ctx();
                let shape = parse_ellipse_like(self.attr(), attributes, ctx, name == "circle");
                self.push_shape(shape);
                self.pop_attr();
            }
            "line" => {
                self.push_attr();
                let ctx = self.ctx();
                let shape = parse_line(self.attr(), attributes, ctx);
                self.push_shape(shape);
                self.pop_attr();
            }
            "polyline" | "polygon" => {
                self.push_attr();
                let ctx = self.ctx();
                let shape = parse_poly(self.attr(), attributes, ctx, name == "polygon");
                self.push_shape(shape);
                self.pop_attr();
            }
            "linearGradient" => self.parse_gradient(attributes, SvgPaintType::LinearGradient),
            "radialGradient" => self.parse_gradient(attributes, SvgPaintType::RadialGradient),
            "stop" => self.parse_stop(attributes),
            "defs" => self.defs = true,
            "svg" => self.parse_svg_attributes(attributes),
            _ => {}
        }
    }
    pub(super) fn end_element(&mut self, name: &str) {
        match name {
            "g" => self.pop_attr(),
            "defs" => self.defs = false,
            _ => {}
        }
    }
    fn parse_svg_attributes(&mut self, attributes: &[(String, String)]) {
        for (name, value) in attributes {
            let ctx = self.ctx();
            if parse_attr(self.attr(), name, value, ctx) {
                continue;
            }
            match name.as_str() {
                "width" => self.image.width = parse_coordinate(ctx, value, 0.0, 0.0),
                "height" => self.image.height = parse_coordinate(ctx, value, 0.0, 0.0),
                "viewBox" => {
                    let mut rest = value.as_str();
                    let mut values = [0.0_f32; 4];
                    let mut parsed = 0;
                    while parsed < 4 {
                        let (number, next) = parse_number(rest);
                        if number.is_empty() {
                            break;
                        }
                        values[parsed] = atof(number);
                        parsed += 1;
                        rest = next;
                        while let Some(byte) = rest.as_bytes().first().copied() {
                            if byte.is_ascii_whitespace() || byte == b'%' || byte == b',' {
                                rest = &rest[1..];
                            } else {
                                break;
                            }
                        }
                        if rest.is_empty() {
                            break;
                        }
                    }
                    if parsed == 4 {
                        self.view_minx = values[0];
                        self.view_miny = values[1];
                        self.view_width = values[2];
                        self.view_height = values[3];
                    }
                }
                "preserveAspectRatio" => {
                    if value.contains("none") {
                        self.align_type = AlignType::None;
                    } else {
                        if value.contains("xMin") {
                            self.align_x = 0;
                        } else if value.contains("xMid") {
                            self.align_x = 1;
                        } else if value.contains("xMax") {
                            self.align_x = 2;
                        }
                        if value.contains("yMin") {
                            self.align_y = 0;
                        } else if value.contains("yMid") {
                            self.align_y = 1;
                        } else if value.contains("yMax") {
                            self.align_y = 2;
                        }
                        self.align_type = if value.contains("slice") {
                            AlignType::Slice
                        } else {
                            AlignType::Meet
                        };
                    }
                }
                _ => {}
            }
        }
    }
    fn image_bounds(&self) -> [f32; 4] {
        let Some(first) = self.image.shapes.first() else {
            return [0.0; 4];
        };
        let mut bounds = first.bounds;
        for shape in &self.image.shapes[1..] {
            bounds[0] = bounds[0].min(shape.bounds[0]);
            bounds[1] = bounds[1].min(shape.bounds[1]);
            bounds[2] = bounds[2].max(shape.bounds[2]);
            bounds[3] = bounds[3].max(shape.bounds[3]);
        }
        bounds
    }
    fn scale_to_viewbox(&mut self, units: &str) {
        let bounds = self.image_bounds();
        if self.view_width == 0.0 {
            if self.image.width > 0.0 {
                self.view_width = self.image.width;
            } else {
                self.view_minx = bounds[0];
                self.view_width = bounds[2] - bounds[0];
            }
        }
        if self.view_height == 0.0 {
            if self.image.height > 0.0 {
                self.view_height = self.image.height;
            } else {
                self.view_miny = bounds[1];
                self.view_height = bounds[3] - bounds[1];
            }
        }
        if self.image.width == 0.0 {
            self.image.width = self.view_width;
        }
        if self.image.height == 0.0 {
            self.image.height = self.view_height;
        }
        let mut tx = -self.view_minx;
        let mut ty = -self.view_miny;
        let mut sx = if self.view_width > 0.0 {
            self.image.width / self.view_width
        } else {
            0.0
        };
        let mut sy = if self.view_height > 0.0 {
            self.image.height / self.view_height
        } else {
            0.0
        };
        let us = 1.0 / super::style::convert_unit_to_pixels(units, self.dpi);
        let view_align = |content: f32, container: f32, kind: u8| -> f32 {
            if kind == 0 {
                0.0
            } else if kind == 2 {
                container - content
            } else {
                (container - content) * 0.5
            }
        };
        if self.align_type == AlignType::Meet {
            sx = sx.min(sy);
            sy = sx;
            tx += view_align(self.view_width * sx, self.image.width, self.align_x) / sx;
            ty += view_align(self.view_height * sy, self.image.height, self.align_y) / sy;
        } else if self.align_type == AlignType::Slice {
            sx = sx.max(sy);
            sy = sx;
            tx += view_align(self.view_width * sx, self.image.width, self.align_x) / sx;
            ty += view_align(self.view_height * sy, self.image.height, self.align_y) / sy;
        }
        sx *= us;
        sy *= us;
        let average = (sx + sy) / 2.0;
        for shape in &mut self.image.shapes {
            shape.bounds = [
                (shape.bounds[0] + tx) * sx,
                (shape.bounds[1] + ty) * sy,
                (shape.bounds[2] + tx) * sx,
                (shape.bounds[3] + ty) * sy,
            ];
            for path in &mut shape.paths {
                path.bounds = [
                    (path.bounds[0] + tx) * sx,
                    (path.bounds[1] + ty) * sy,
                    (path.bounds[2] + tx) * sx,
                    (path.bounds[3] + ty) * sy,
                ];
                for point in &mut path.pts {
                    point[0] = (point[0] + tx) * sx;
                    point[1] = (point[1] + ty) * sy;
                }
            }
            shape.stroke_width *= average;
            shape.stroke_dash_offset *= average;
            for dash in &mut shape.stroke_dash_array {
                *dash *= average;
            }
        }
    }
}

/// `nsvgParse(input, "mm", 96)` (`NSVGUtils.cpp:146-154`, `nanosvg.h:3002-3032`).
pub fn parse_svg(data: &str) -> SvgImage {
    let mut parser = Parser::new();
    parse_xml(data, &mut parser);
    parser.create_gradients();
    parser.scale_to_viewbox("mm");
    parser.image
}
