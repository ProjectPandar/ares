//! `TriangleMesh.cpp:1479-1495` `its_volume`, shared by import repair, STL
//! export unit conversion, `--info`, saved-project unit conversion, and
//! indexed winding checks. Eigen evaluates `C.squaredNorm()` as `x + (y + z)`
//! and `normal.dot(triangle[0] - p0)` as `(x + y) + z` with `C / C.norm()`;
//! keep that order and float precision here.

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
        let squared = cross[0] * cross[0] + (cross[1] * cross[1] + cross[2] * cross[2]);
        let length = squared.sqrt();
        let normal = if squared > 0.0 {
            cross.map(|component| component / length)
        } else {
            cross
        };
        let area = 0.5 * length;
        let offset = minus(a, origin);
        let height = (normal[0] * offset[0] + normal[1] * offset[1]) + normal[2] * offset[2];
        volume += (area * height) / 3.0;
    }
    volume
}

fn minus(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|axis| a[axis] - b[axis])
}
