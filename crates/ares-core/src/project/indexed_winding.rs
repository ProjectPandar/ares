// TriangleMesh.cpp::its_volume / its_flip_triangles, for already validated indices.
pub(super) fn flip_if_negative<I: Copy>(
    vertices: &[[f32; 3]],
    triangles: &mut [[I; 3]],
    index: impl Fn(I) -> usize,
) {
    if signed_volume(
        vertices,
        triangles.iter().map(|triangle| triangle.map(&index)),
    ) < 0.0
    {
        for triangle in triangles {
            triangle.swap(1, 2);
        }
    }
}

fn signed_volume(vertices: &[[f32; 3]], triangles: impl Iterator<Item = [usize; 3]>) -> f32 {
    let Some(&origin) = vertices.first() else {
        return 0.0;
    };
    triangles.fold(0.0, |volume, triangle| {
        let [a, b, c] = triangle.map(|index| vertices[index]);
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let cross = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let norm = (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        let normal = if norm == 0.0 {
            cross
        } else {
            cross.map(|component| component / norm)
        };
        let height = normal[0] * (a[0] - origin[0])
            + normal[1] * (a[1] - origin[1])
            + normal[2] * (a[2] - origin[2]);
        volume + 0.5 * norm * height / 3.0
    })
}
