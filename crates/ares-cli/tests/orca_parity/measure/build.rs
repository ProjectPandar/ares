//! Mesh and transform builders shared by the constructed measure fixtures.

pub enum Pairs {
    All,
    None,
    Types(&'static [(i32, i32)]),
}

pub struct Click {
    pub face: usize,
    pub point: [f64; 3],
    pub only_select_plane: bool,
    pub transform: &'static str,
}

pub struct Fixture {
    pub name: &'static str,
    pub vertices: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
    pub transforms: Vec<(&'static str, [[f64; 4]; 4])>,
    pub clicks: Vec<Click>,
    pub pairs: Pairs,
}

pub struct Mesh {
    pub vertices: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

impl Mesh {
    pub fn new() -> Self {
        Self {
            vertices: Vec::new(),
            triangles: Vec::new(),
        }
    }
    pub fn vert(&mut self, p: [f64; 3]) -> u32 {
        self.vertices.push([p[0] as f32, p[1] as f32, p[2] as f32]);
        (self.vertices.len() - 1) as u32
    }
    pub fn tri(&mut self, a: u32, b: u32, c: u32) -> u32 {
        self.triangles.push([a, b, c]);
        (self.triangles.len() - 1) as u32
    }
    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) -> u32 {
        let first = self.tri(a, b, c);
        self.tri(a, c, d);
        first
    }
}

pub fn ident() -> [[f64; 4]; 4] {
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}
pub fn translation(x: f64, y: f64, z: f64) -> [[f64; 4]; 4] {
    let mut m = ident();
    m[0][3] = x;
    m[1][3] = y;
    m[2][3] = z;
    m
}
pub fn scale(x: f64, y: f64, z: f64) -> [[f64; 4]; 4] {
    let mut m = ident();
    m[0][0] = x;
    m[1][1] = y;
    m[2][2] = z;
    m
}
pub fn rot_z(deg: f64) -> [[f64; 4]; 4] {
    let (c, s) = deg.to_radians().sin_cos();
    let mut m = ident();
    m[0][0] = c;
    m[0][1] = -s;
    m[1][0] = s;
    m[1][1] = c;
    m
}
pub fn rot_x(deg: f64) -> [[f64; 4]; 4] {
    let (c, s) = deg.to_radians().sin_cos();
    let mut m = ident();
    m[1][1] = c;
    m[1][2] = -s;
    m[2][1] = s;
    m[2][2] = c;
    m
}
pub fn mul(a: [[f64; 4]; 4], b: [[f64; 4]; 4]) -> [[f64; 4]; 4] {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..4).map(|k| a[r][k] * b[k][c]).sum()))
}

pub fn add_prism(
    mesh: &mut Mesh,
    poly: &[[f64; 2]],
    z0: f64,
    z1: f64,
    transform: Option<[[f64; 4]; 4]>,
) {
    let tp = |p: [f64; 2], z: f64| -> [f64; 3] {
        let (x, y) = (p[0], p[1]);
        if let Some(t) = transform {
            [
                t[0][0] * x + t[0][1] * y + t[0][2] * z + t[0][3],
                t[1][0] * x + t[1][1] * y + t[1][2] * z + t[1][3],
                t[2][0] * x + t[2][1] * y + t[2][2] * z + t[2][3],
            ]
        } else {
            [x, y, z]
        }
    };
    let n = poly.len();
    let bot: Vec<u32> = poly.iter().map(|&p| mesh.vert(tp(p, z0))).collect();
    let top: Vec<u32> = poly.iter().map(|&p| mesh.vert(tp(p, z1))).collect();
    for i in 0..n {
        let j = (i + 1) % n;
        mesh.quad(bot[i], bot[j], top[j], top[i]);
    }
    mesh.tri(top[0], top[1], top[2]);
    for i in 2..n - 1 {
        mesh.tri(top[0], top[i], top[i + 1]);
    }
    mesh.tri(bot[0], bot[2], bot[1]);
    for i in 2..n - 1 {
        mesh.tri(bot[0], bot[i + 1], bot[i]);
    }
}

pub fn add_tube(mesh: &mut Mesh, outer: &[[f64; 2]], inner: &[[f64; 2]], z0: f64, z1: f64) {
    let n = outer.len();
    let ob: Vec<u32> = outer.iter().map(|&p| mesh.vert([p[0], p[1], z0])).collect();
    let ot: Vec<u32> = outer.iter().map(|&p| mesh.vert([p[0], p[1], z1])).collect();
    let ib: Vec<u32> = inner.iter().map(|&p| mesh.vert([p[0], p[1], z0])).collect();
    let it: Vec<u32> = inner.iter().map(|&p| mesh.vert([p[0], p[1], z1])).collect();
    for i in 0..n {
        let j = (i + 1) % n;
        mesh.quad(ob[i], ob[j], ot[j], ot[i]);
        mesh.tri(ib[i], it[j], ib[j]);
        mesh.tri(ib[i], it[i], it[j]);
    }
    mesh.quad(ot[0], ot[1], it[1], it[0]);
    for i in 1..n {
        let j = (i + 1) % n;
        mesh.quad(ot[i], ot[j], it[j], it[i]);
    }
    mesh.tri(ob[0], ib[1], ob[1]);
    mesh.tri(ob[0], ib[0], ib[1]);
    for i in 1..n {
        let j = (i + 1) % n;
        mesh.tri(ob[i], ib[j], ob[j]);
        mesh.tri(ob[i], ib[i], ib[j]);
    }
}

pub fn circle_poly(n: usize, r: f64, (cx, cy): (f64, f64), (a0, a1): (f64, f64)) -> Vec<[f64; 2]> {
    (0..n)
        .map(|i| {
            let a = if a1 - a0 == 360.0 {
                a0 + (a1 - a0) * i as f64 / n as f64
            } else {
                a0 + (a1 - a0) * i as f64 / (n.max(1) - 1) as f64
            };
            let rad = a.to_radians();
            [cx + r * rad.cos(), cy + r * rad.sin()]
        })
        .collect()
}
