use ares_core::{
    CutConnectorShape as Shape, CutConnectorStyle as Style, CutConnectorType as Kind, PlaterSession,
};

use super::super::cut_support::plug_template;

fn raw_extents(e: [f64; 6], radius: f64, height: f64, r: &[f64; 9]) -> [f64; 6] {
    let mut x_min = f64::INFINITY;
    let mut x_max = f64::NEG_INFINITY;
    let mut y_min = f64::INFINITY;
    let mut y_max = f64::NEG_INFINITY;
    let mut z_min = f64::INFINITY;
    let mut z_max = f64::NEG_INFINITY;
    for index in 0..8 {
        let lx = if index & 1 == 0 { e[0] } else { e[1] } * radius;
        let ly = if index & 2 == 0 { e[2] } else { e[3] } * radius;
        let lz = if index & 4 == 0 { e[4] } else { e[5] } * height;
        let x = r[0] * lx + r[3] * ly + r[6] * lz;
        let y = r[1] * lx + r[4] * ly + r[7] * lz;
        let z = r[2] * lx + r[5] * ly + r[8] * lz;
        x_min = x_min.min(x);
        x_max = x_max.max(x);
        y_min = y_min.min(y);
        y_max = y_max.max(y);
        z_min = z_min.min(z);
        z_max = z_max.max(z);
    }
    [x_min, x_max, y_min, y_max, z_min, z_max]
}

pub(super) struct CheckCtx {
    pub(super) kind: Kind,
    pub(super) style: Style,
    pub(super) shape: Shape,
    pub(super) e: [f64; 6],
    pub(super) radius: f64,
    pub(super) height: f64,
}

#[derive(Clone, Copy)]
pub(super) struct Direction {
    axis: usize,
    positive: bool,
    name: &'static str,
}

pub(super) fn directions() -> [Direction; 6] {
    [
        Direction {
            axis: 0,
            positive: true,
            name: "+x",
        },
        Direction {
            axis: 0,
            positive: false,
            name: "-x",
        },
        Direction {
            axis: 1,
            positive: true,
            name: "+y",
        },
        Direction {
            axis: 1,
            positive: false,
            name: "-y",
        },
        Direction {
            axis: 2,
            positive: true,
            name: "bottom",
        },
        Direction {
            axis: 2,
            positive: false,
            name: "top",
        },
    ]
}

fn best_turn(
    session: &mut PlaterSession,
    dir: Direction,
    ctx: &CheckCtx,
) -> (ares_core::CutPlaneState, [f64; 6]) {
    if dir.axis >= 2 {
        let chosen = session.cut_plane_set_rotation([0.0, 0.0, 0.0]).unwrap();
        let offsets = raw_extents(ctx.e, ctx.radius, ctx.height, &chosen.rotation);
        return (chosen, offsets);
    }
    let initial = session.cut_plane_set_rotation([0.0, 0.0, 0.0]).unwrap();
    let initial_offsets = raw_extents(ctx.e, ctx.radius, ctx.height, &initial.rotation);
    let mut best = if dir.positive {
        initial_offsets[dir.axis * 2 + 1]
    } else {
        -initial_offsets[dir.axis * 2]
    };
    let mut chosen_deg = 0.0;
    for deg in (5..360).step_by(5) {
        let state = session
            .cut_plane_set_rotation([0.0, 0.0, deg as f64])
            .unwrap();
        let offsets = raw_extents(ctx.e, ctx.radius, ctx.height, &state.rotation);
        let extent = if dir.positive {
            offsets[dir.axis * 2 + 1]
        } else {
            -offsets[dir.axis * 2]
        };
        if extent > best {
            best = extent;
            chosen_deg = deg as f64;
        }
    }
    let chosen = session
        .cut_plane_set_rotation([0.0, 0.0, chosen_deg])
        .unwrap();
    let offsets = raw_extents(ctx.e, ctx.radius, ctx.height, &chosen.rotation);
    (chosen, offsets)
}

pub(super) fn check_direction(
    session: &mut PlaterSession,
    dir: Direction,
    ctx: &CheckCtx,
    checked: &mut usize,
) {
    let (chosen, chosen_offsets) = best_turn(session, dir, ctx);
    let r = chosen.rotation;
    let offset = chosen.instance_offset;
    let bounds = [chosen.bounds_min, chosen.bounds_max];
    let extent = chosen_offsets[dir.axis * 2 + usize::from(dir.positive)];
    let base = match dir.axis {
        0 => [
            if dir.positive {
                bounds[1][0] - extent
            } else {
                bounds[0][0] - extent
            },
            chosen.center[1],
            chosen.center[2],
        ],
        1 => [
            chosen.center[0],
            if dir.positive {
                bounds[1][1] - extent
            } else {
                bounds[0][1] - extent
            },
            chosen.center[2],
        ],
        _ => [
            chosen.center[0],
            chosen.center[1],
            if dir.positive {
                bounds[1][2] - extent
            } else {
                bounds[0][2] - extent
            },
        ],
    };
    let sign_cases = if dir.positive {
        [(-0.01, false), (0.01, true)]
    } else {
        [(0.01, false), (-0.01, true)]
    };
    for (sign, expected_outside) in sign_cases {
        let mut world = base;
        world[dir.axis] += sign;
        let mut connector = plug_template();
        connector.attributes.kind = ctx.kind;
        connector.attributes.style = ctx.style;
        connector.attributes.shape = ctx.shape;
        connector.radius = ctx.radius as f32;
        connector.height = ctx.height as f32;
        connector.rotation = r;
        connector.position = [
            world[0] - offset[0],
            world[1] - offset[1],
            world[2] - offset[2],
        ];
        session.cut_connectors_replace(vec![connector]).unwrap();
        let validation = session.cut_connector_validation().unwrap();
        assert_eq!(
            validation.outside_contour, 0,
            "{:?}/{:?}/{:?} {} {sign}: {validation:?}",
            ctx.kind, ctx.style, ctx.shape, dir.name
        );
        assert_eq!(
            validation.outside_object,
            u32::from(expected_outside),
            "{:?}/{:?}/{:?} {} {sign}: {validation:?}",
            ctx.kind,
            ctx.style,
            ctx.shape,
            dir.name
        );
        *checked += 1;
    }
}
