//! `TriangleMesh.cpp:1479-1495` `its_volume`, shared by import repair, STL
//! export unit conversion, `--info`, saved-project unit conversion, and
//! indexed winding checks. Eigen evaluates three-element dots and norms as
//! `x + (y + z)`; keep that order and float precision here.

pub(crate) trait TriangleIndex: Copy {
    fn index(self) -> usize;
}

impl TriangleIndex for u32 {
    fn index(self) -> usize {
        self as usize
    }
}

impl TriangleIndex for usize {
    fn index(self) -> usize {
        self
    }
}

pub(crate) fn its_volume<I: TriangleIndex>(
    vertices: &[[f32; 3]],
    triangles: impl IntoIterator<Item = [I; 3]>,
) -> f32 {
    let Some(&origin) = vertices.first() else {
        return 0.0;
    };
    let mut volume = 0.0_f32;
    for triangle in triangles {
        let [a, b, c] = triangle.map(|index| vertices[index.index()]);
        let u = minus(b, a);
        let v = minus(c, a);
        let cross = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let squared = dot(cross, cross);
        let length = squared.sqrt();
        let normal = if squared > 0.0 {
            cross.map(|component| component / length)
        } else {
            cross
        };
        let area = 0.5 * length;
        let height = dot(normal, minus(a, origin));
        volume += (area * height) / 3.0;
    }
    volume
}

fn minus(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|axis| a[axis] - b[axis])
}

fn dot([x, y, z]: [f32; 3], [a, b, c]: [f32; 3]) -> f32 {
    x * a + (y * b + z * c)
}
