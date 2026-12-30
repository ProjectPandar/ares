//! nanosvg gradient definitions and resolution (`nanosvg.h:2647-2757,2972-3000`).

use super::parse::Parser;
use super::style::{SvgPaintType, parse_attr};

#[derive(Clone, Debug)]
pub(super) struct Gradient {
    id: String,
    kind: SvgPaintType,
    stops: usize,
    reference: String,
}

impl Parser {
    pub(super) fn parse_gradient(&mut self, attributes: &[(String, String)], kind: SvgPaintType) {
        let mut gradient = Gradient {
            id: String::new(),
            kind,
            stops: 0,
            reference: String::new(),
        };
        for (name, value) in attributes {
            let ctx = self.ctx();
            match name.as_str() {
                "id" => gradient.id = value.chars().take(63).collect(),
                "gradientUnits" | "gradientTransform" | "cx" | "cy" | "r" | "fx" | "fy" | "x1"
                | "y1" | "x2" | "y2" | "spreadMethod" => {}
                "xlink:href" => {
                    gradient.reference = value.get(1..).unwrap_or("").chars().take(62).collect();
                }
                _ => {
                    parse_attr(self.attr(), name, value, ctx);
                }
            }
        }
        self.gradients.insert(0, gradient);
    }
    pub(super) fn parse_stop(&mut self, attributes: &[(String, String)]) {
        if let Some(attr) = self.attrs.last_mut() {
            attr.stop_offset = 0.0;
            attr.stop_opacity = 1.0;
        }
        let ctx = self.ctx();
        for (name, value) in attributes {
            parse_attr(self.attr(), name, value, ctx);
        }
        if let Some(gradient) = self.gradients.first_mut() {
            gradient.stops += 1;
        }
    }
    fn resolve_gradient(&self, id: &str) -> Option<SvgPaintType> {
        let mut data = self.gradients.iter().find(|gradient| gradient.id == id)?;
        let original = data;
        for _ in 0..=32 {
            if data.stops > 0 {
                return Some(original.kind);
            }
            let next = self
                .gradients
                .iter()
                .find(|gradient| gradient.id == data.reference)?;
            if std::ptr::eq(next, data) {
                break;
            }
            data = next;
        }
        None
    }
    pub(super) fn create_gradients(&mut self) {
        let fill = self
            .image
            .shapes
            .iter()
            .map(|shape| {
                (shape.fill.kind == SvgPaintType::Undefined && !shape.fill_gradient.is_empty())
                    .then(|| self.resolve_gradient(&shape.fill_gradient))
                    .flatten()
            })
            .collect::<Vec<_>>();
        let stroke = self
            .image
            .shapes
            .iter()
            .map(|shape| {
                (shape.stroke.kind == SvgPaintType::Undefined && !shape.stroke_gradient.is_empty())
                    .then(|| self.resolve_gradient(&shape.stroke_gradient))
                    .flatten()
            })
            .collect::<Vec<_>>();
        for ((shape, fill_kind), stroke_kind) in self.image.shapes.iter_mut().zip(fill).zip(stroke)
        {
            if shape.fill.kind == SvgPaintType::Undefined {
                if let Some(kind) = fill_kind {
                    shape.fill.kind = kind;
                }
                if shape.fill.kind == SvgPaintType::Undefined {
                    shape.fill.kind = SvgPaintType::None;
                }
            }
            if shape.stroke.kind == SvgPaintType::Undefined {
                if let Some(kind) = stroke_kind {
                    shape.stroke.kind = kind;
                }
                if shape.stroke.kind == SvgPaintType::Undefined {
                    shape.stroke.kind = SvgPaintType::None;
                }
            }
        }
    }
}
