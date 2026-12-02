use crate::{
    fill::{extended_object_bounding_box, multiline::MultilineFillParams},
    geometry::{BoundingBox, CoordinateScale, Point, Polyline},
};

pub(super) fn generate(
    params: MultilineFillParams,
    bounds: BoundingBox,
    mut cover: BoundingBox,
    infill_layer: usize,
    scale: CoordinateScale,
) -> Vec<Polyline> {
    let d1 = (params.spacing / scale.factor()) as i64 * i64::from(params.multiline);
    let period = ((2.0 * d1 as f64 / f64::from(params.density)) * std::f64::consts::SQRT_2) as i64;
    let d2 = (0.5 * period as f64 - d1 as f64) as i64;
    let row_spacing = period / 2;
    cover.offset(period);

    // FillRectilinear.cpp:3165–3185 phases the rows and the diagonal through
    // the box center, then limits row generation to the rotated surface.
    let bounds = extended_object_bounding_box(bounds);
    let center = bounds.center();
    let transpose = |point: Point| {
        Point::new(
            center.x() + point.y() - center.y(),
            center.y() + point.x() - center.x(),
        )
    };
    let transposed = infill_layer % 2 == 1;
    if transposed {
        cover = BoundingBox::new(transpose(cover.min()), transpose(cover.max()));
    }
    let align =
        |coordinate: i64, origin: i64| origin + (coordinate - origin).div_euclid(period) * period;
    let xmin = align(bounds.min().x(), center.x());
    let ymin = align(bounds.min().y(), center.y());
    let first_x = xmin + ((cover.min().x() - xmin).div_euclid(period) - 1) * period;
    let last_x = xmin + (div_ceil(cover.max().x() - xmin, period) + 1) * period;
    let first_row = (cover.min().y() - ymin).div_euclid(row_spacing) - 1;
    let last_row = div_ceil(cover.max().y() - ymin, row_spacing) + 1;

    let mut normal = Vec::with_capacity((((last_x - first_x) / period) * 5) as usize);
    let mut x = first_x;
    while x < last_x {
        normal.extend([
            Point::new(x, d1 / 2),
            Point::new(x + d1 / 2, d1 / 2),
            Point::new(x + d1 / 2 + d2, d1 / 2 + d2),
            Point::new(x + d1 / 2 + d2 + d1, d1 / 2 + d2),
            Point::new(x + period - d1 / 2, d1 / 2),
        ]);
        x += period;
    }
    let flipped = normal
        .iter()
        .map(|p| Point::new(p.x(), row_spacing - p.y()))
        .collect::<Vec<_>>();
    (first_row..=last_row)
        .map(|row| {
            let template = if row % 2 == 0 { &normal } else { &flipped };
            let y = ymin + row * row_spacing;
            Polyline::new(
                template
                    .iter()
                    .map(|p| Point::new(p.x(), p.y() + y))
                    .map(|p| if transposed { transpose(p) } else { p })
                    .collect(),
            )
        })
        .collect()
}

fn div_ceil(value: i64, divisor: i64) -> i64 {
    value.div_euclid(divisor) + i64::from(value.rem_euclid(divisor) != 0)
}
