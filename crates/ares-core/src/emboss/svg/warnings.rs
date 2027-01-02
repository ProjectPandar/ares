//! `GLGizmoSVG.cpp:1058-1205` shape warnings for SVG emboss shapes.

use super::style::SvgPaintType;
use super::{EmbossSvgShape, SvgPath, SvgShape};

fn add_comma_separated(result: &mut String, add: &str) {
    if !result.is_empty() {
        result.push_str(", ");
    }
    result.push_str(add);
}

fn is_closed(paths: &[SvgPath]) -> bool {
    paths.last().is_some_and(|path| path.closed)
}

fn opacity_warning(opacity: f32) -> Option<String> {
    if opacity - 1.0 + 1e-4 <= 0.0 {
        Some(format!("Opacity ({opacity})"))
    } else {
        None
    }
}

fn gradient_warning(gradient: &str) -> Option<String> {
    (!gradient.is_empty()).then(|| format!("Color gradient ({gradient})"))
}

fn paint_warning(paint: SvgPaintType, gradient: &str, stroke: bool) -> Option<String> {
    match paint {
        SvgPaintType::Undefined => Some(if stroke {
            "Undefined stroke type".to_owned()
        } else {
            "Undefined fill type".to_owned()
        }),
        SvgPaintType::LinearGradient if gradient.is_empty() => Some("Linear gradient".to_owned()),
        SvgPaintType::RadialGradient if gradient.is_empty() => Some("Radial gradient".to_owned()),
        _ => None,
    }
}

fn create_fill_warning(shape: &SvgShape) -> String {
    if !shape.visible || shape.fill.kind == SvgPaintType::None {
        return String::new();
    }
    let mut warning = String::new();
    if let Some(opacity) = opacity_warning(shape.opacity) {
        add_comma_separated(&mut warning, &opacity);
    }
    if let Some(gradient) = gradient_warning(&shape.fill_gradient) {
        add_comma_separated(&mut warning, &gradient);
    }
    if let Some(paint) = paint_warning(shape.fill.kind, &shape.fill_gradient, false) {
        add_comma_separated(&mut warning, &paint);
    }
    if shape.fill.kind != SvgPaintType::None && !is_closed(&shape.paths) {
        add_comma_separated(&mut warning, "Open filled path");
    }
    warning
}

fn create_stroke_warning(shape: &SvgShape) -> String {
    if !shape.visible || shape.stroke.kind == SvgPaintType::None || shape.stroke_width <= 1e-5 {
        return String::new();
    }
    let mut warning = String::new();
    if let Some(opacity) = opacity_warning(shape.opacity) {
        add_comma_separated(&mut warning, &opacity);
    }
    if let Some(gradient) = gradient_warning(&shape.stroke_gradient) {
        add_comma_separated(&mut warning, &gradient);
    }
    if let Some(paint) = paint_warning(shape.stroke.kind, &shape.stroke_gradient, true) {
        add_comma_separated(&mut warning, &paint);
    }
    warning
}

struct WarningList {
    values: Option<Vec<String>>,
}

impl WarningList {
    fn new() -> Self {
        Self { values: None }
    }
    fn add(&mut self, size: usize, index: usize, message: &str) {
        let values = self.values.get_or_insert_with(|| vec![String::new(); size]);
        if values.len() <= index {
            values.resize(index + 1, String::new());
        }
        if values[index].is_empty() {
            values[index] = message.to_owned();
        } else {
            values[index].push('\n');
            values[index].push_str(message);
        }
    }
    fn finish(self) -> Vec<String> {
        self.values.unwrap_or_default()
    }
}

/// `create_shape_warnings` (`GLGizmoSVG.cpp:1132-1205`).
pub fn create_shape_warnings(shape: &EmbossSvgShape, scale: f32) -> Vec<String> {
    let image = &shape.image;
    let size = image.shapes.len() * 2;
    let mut result = WarningList::new();
    if !shape.is_healed {
        for item in &shape.shapes_with_ids {
            if !item.is_healed {
                result.add(
                    size,
                    item.id as usize,
                    "Path can't be healed from self-intersection and multiple points.",
                );
            }
        }
        result.add(
            size,
            0,
            "Final shape contains self-intersection or multiple points with same coordinate.",
        );
    }
    for (shape_index, item) in image.shapes.iter().enumerate() {
        if !item.visible {
            result.add(
                size,
                shape_index * 2,
                &format!("Shape is marked as invisible ({}).", item.id),
            );
            continue;
        }
        let fill_warning = create_fill_warning(item);
        if !fill_warning.is_empty() {
            result.add(
                size,
                shape_index * 2,
                &format!(
                    "Fill of shape ({}) contains unsupported: {}.",
                    item.id, fill_warning
                ),
            );
        }
        if item.stroke_width <= 1e-3 * scale {
            result.add(
                size,
                shape_index * 2,
                &format!(
                    "Stroke of shape ({}) is too thin (minimal width is 0.001 mm).",
                    item.id
                ),
            );
            continue;
        }
        let stroke_warning = create_stroke_warning(item);
        if !stroke_warning.is_empty() {
            result.add(
                size,
                shape_index * 2 + 1,
                &format!(
                    "Stroke of shape ({}) contains unsupported: {}.",
                    item.id, stroke_warning
                ),
            );
        }
    }
    result.finish()
}
