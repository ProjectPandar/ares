//! Constructed measure-probe fixtures (no committed recorded outputs).

use super::build::*;

fn click(face: usize, point: [f64; 3]) -> Click {
    Click {
        face,
        point,
        only_select_plane: false,
        transform: "identity",
    }
}

pub fn fixtures() -> Vec<Fixture> {
    let mut out = Vec::new();
    let id = ident();
    // cube
    let mut m = Mesh::new();
    for p in [
        [-1., -1., -1.],
        [1., -1., -1.],
        [1., 1., -1.],
        [-1., 1., -1.],
        [-1., -1., 1.],
        [1., -1., 1.],
        [1., 1., 1.],
        [-1., 1., 1.],
    ] {
        m.vert(p);
    }
    for [a, b, c] in [
        [4, 5, 6],
        [4, 6, 7],
        [0, 2, 1],
        [0, 3, 2],
        [0, 1, 5],
        [0, 5, 4],
        [3, 7, 6],
        [3, 6, 2],
        [0, 4, 7],
        [0, 7, 3],
        [1, 2, 6],
        [1, 6, 5],
    ] {
        m.tri(a, b, c);
    }
    let mut cube_clicks = vec![
        click(0, [0.8, -0.8, 1.0]),
        click(0, [0.95, -0.95, 1.0]),
        click(0, [0.4, -1.0, 1.0]),
        click(0, [0.0, 0.0, 1.0]),
        Click {
            face: 0,
            point: [0.95, -0.95, 1.0],
            only_select_plane: true,
            transform: "identity",
        },
    ];
    cube_clicks.push(Click {
        face: 0,
        point: [-0.8, 0.8, 1.0],
        only_select_plane: false,
        transform: "mirror",
    });
    cube_clicks.push(Click {
        face: 0,
        point: [0.8, -0.8, 1.0],
        only_select_plane: false,
        transform: "mirror",
    });
    out.push(Fixture {
        name: "cube",
        vertices: m.vertices,
        triangles: m.triangles,
        transforms: vec![
            ("identity", id),
            ("rotate", rot_z(30.0)),
            ("mirror", scale(-1.0, 1.0, 1.0)),
        ],
        clicks: cube_clicks,
        pairs: Pairs::All,
    });
    // wedge
    let mut m = Mesh::new();
    add_prism(&mut m, &[[0., 0.], [4., 0.], [0., 3.]], 0.0, 2.0, None);
    out.push(Fixture {
        name: "wedge",
        vertices: m.vertices,
        triangles: m.triangles,
        transforms: vec![
            ("identity", id),
            ("mirror", scale(-1.0, 1.0, 1.0)),
            ("scale", scale(1.5, 0.75, 2.0)),
        ],
        clicks: vec![click(0, [0.5, 0.2, 2.0])],
        pairs: Pairs::All,
    });
    // square ring
    let mut m = Mesh::new();
    add_tube(
        &mut m,
        &[[-2., -2.], [2., -2.], [2., 2.], [-2., 2.]],
        &[[-0.4, -0.4], [0.4, -0.4], [0.4, 0.4], [-0.4, 0.4]],
        0.0,
        2.0,
    );
    out.push(Fixture {
        name: "square_ring",
        vertices: m.vertices,
        triangles: m.triangles,
        transforms: vec![("identity", id)],
        clicks: vec![click(0, [0.2, 0.0, 2.0]), click(0, [0.7, 0.0, 2.0])],
        pairs: Pairs::Types(&[(8, 8), (2, 8)]),
    });
    // open sheet
    let mut m = Mesh::new();
    let a = m.vert([-1., -1., 0.]);
    let b = m.vert([1., -1., 0.]);
    let c = m.vert([1., 1., 0.]);
    let d = m.vert([-1., 1., 0.]);
    m.tri(a, b, c);
    m.tri(a, c, d);
    out.push(Fixture {
        name: "open_sheet",
        vertices: m.vertices,
        triangles: m.triangles,
        transforms: vec![("identity", id)],
        clicks: vec![click(0, [0.0, 0.0, 0.0])],
        pairs: Pairs::Types(&[(8, 8)]),
    });
    // non-manifold
    let mut m = Mesh::new();
    let a = m.vert([0., 0., 0.]);
    let b = m.vert([1., 0., 0.]);
    let c = m.vert([0., 1., 0.]);
    let d = m.vert([0., -1., 0.]);
    let e = m.vert([0., 0., 1.]);
    m.tri(a, b, c);
    m.tri(a, b, d);
    m.tri(a, b, e);
    out.push(Fixture {
        name: "nonmanifold",
        vertices: m.vertices,
        triangles: m.triangles,
        transforms: vec![("identity", id)],
        clicks: vec![click(0, [0.2, 0.2, 0.0])],
        pairs: Pairs::Types(&[(8, 8)]),
    });
    // polygons
    for (n, pairs) in [(5, Pairs::All), (8, Pairs::None)] {
        let mut m = Mesh::new();
        add_prism(
            &mut m,
            &circle_poly(n, 3.0, (0., 0.), (0., 360.)),
            -1.0,
            1.0,
            None,
        );
        out.push(Fixture {
            name: if n == 5 { "polygon5" } else { "polygon8" },
            vertices: m.vertices,
            triangles: m.triangles,
            transforms: vec![("identity", id)],
            clicks: vec![click(0, [0.0, 0.0, 1.0])],
            pairs,
        });
    }
    // circles
    let circle_clicks = || vec![click(0, [3.7, 0.0, 1.0]), click(0, [0.0, 0.0, 1.0])];
    let mut m = Mesh::new();
    add_prism(
        &mut m,
        &circle_poly(9, 4.0, (0., 0.), (0., 360.)),
        -1.0,
        1.0,
        None,
    );
    out.push(Fixture {
        name: "circle9",
        vertices: m.vertices,
        triangles: m.triangles,
        transforms: vec![
            ("identity", id),
            ("scale", scale(2.0, 1.0, 0.5)),
            ("mirror", scale(-1.0, 1.0, 1.0)),
            ("rotate", rot_z(30.0)),
        ],
        clicks: circle_clicks(),
        pairs: Pairs::Types(&[(4, 4), (4, 8), (8, 8)]),
    });
    let mut m = Mesh::new();
    add_prism(
        &mut m,
        &circle_poly(24, 4.0, (0., 0.), (0., 360.)),
        -1.0,
        1.0,
        None,
    );
    out.push(Fixture {
        name: "circle24",
        vertices: m.vertices,
        triangles: m.triangles,
        transforms: vec![
            ("identity", id),
            ("scale", scale(2.0, 1.0, 0.5)),
            ("mirror", scale(-1.0, 1.0, 1.0)),
        ],
        clicks: circle_clicks(),
        pairs: Pairs::None,
    });
    let mut m = Mesh::new();
    add_prism(
        &mut m,
        &circle_poly(120, 4.0, (0., 0.), (0., 360.)),
        -1.0,
        1.0,
        None,
    );
    out.push(Fixture {
        name: "circle120",
        vertices: m.vertices,
        triangles: m.triangles,
        transforms: vec![("identity", id)],
        clicks: circle_clicks(),
        pairs: Pairs::None,
    });
    // tube
    let mut m = Mesh::new();
    add_tube(
        &mut m,
        &circle_poly(12, 5.0, (0., 0.), (0., 360.)),
        &circle_poly(12, 4.4, (0., 0.), (0., 360.)),
        -1.0,
        1.0,
    );
    out.push(Fixture {
        name: "tube",
        vertices: m.vertices,
        triangles: m.triangles,
        transforms: vec![("identity", id), ("mirror", scale(-1.0, 1.0, 1.0))],
        clicks: vec![click(0, [4.7, 0.0, 1.0]), click(0, [4.8, 0.0, 1.0])],
        pairs: Pairs::Types(&[(4, 4), (4, 8), (8, 8)]),
    });
    // two cylinders
    let mut m = Mesh::new();
    add_prism(
        &mut m,
        &circle_poly(12, 3.0, (-5.0, 0.), (0., 360.)),
        -1.0,
        1.0,
        None,
    );
    let tilt = mul(translation(5.0, 0.0, 0.0), rot_x(35.0));
    add_prism(
        &mut m,
        &circle_poly(12, 2.0, (0., 0.), (0., 360.)),
        -1.0,
        1.0,
        Some(tilt),
    );
    out.push(Fixture {
        name: "two_cylinders",
        vertices: m.vertices,
        triangles: m.triangles,
        transforms: vec![("identity", id)],
        clicks: vec![click(0, [-4.8, 0.0, 1.0])],
        pairs: Pairs::Types(&[(4, 4), (4, 8), (8, 8)]),
    });
    // D shape arc
    let mut m = Mesh::new();
    let arc: Vec<[f64; 2]> = (0..=12)
        .map(|i| {
            let a = (-90.0 + 180.0 * i as f64 / 12.0).to_radians();
            [5.0 * a.cos(), 5.0 * a.sin()]
        })
        .collect();
    add_prism(&mut m, &arc, -1.0, 1.0, None);
    out.push(Fixture {
        name: "arc_d",
        vertices: m.vertices,
        triangles: m.triangles,
        transforms: vec![
            ("identity", id),
            ("scale", scale(2.0, 1.0, 0.5)),
            ("mirror", scale(-1.0, 1.0, 1.0)),
        ],
        clicks: vec![click(0, [4.8, 0.0, 1.0])],
        pairs: Pairs::Types(&[(4, 4), (4, 8), (2, 4), (8, 8)]),
    });
    // small arc
    let mut m = Mesh::new();
    let mut pts = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 4.0]];
    for i in 1..=5 {
        let a = (45.0 * i as f64 / 5.0).to_radians();
        pts.push([8.0 + 2.0 * a.cos(), 4.0 + 2.0 * a.sin()]);
    }
    pts.extend_from_slice(&[[8.0, 6.0], [0.0, 6.0]]);
    add_prism(&mut m, &pts, 0.0, 2.0, None);
    out.push(Fixture {
        name: "small_arc",
        vertices: m.vertices,
        triangles: m.triangles,
        transforms: vec![("identity", id)],
        clicks: vec![click(0, [9.0, 5.0, 2.0])],
        pairs: Pairs::Types(&[(8, 8)]),
    });
    out
}
