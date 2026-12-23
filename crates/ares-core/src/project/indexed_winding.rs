// TriangleMesh.cpp::its_volume / its_flip_triangles, for already validated indices.
pub(super) fn flip_if_negative<I: Copy>(
    vertices: &[[f32; 3]],
    triangles: &mut [[I; 3]],
    index: impl Fn(I) -> usize,
) {
    if crate::its_volume::its_volume(
        vertices,
        triangles.iter().map(|triangle| triangle.map(&index)),
    ) < 0.0
    {
        for triangle in triangles {
            triangle.swap(1, 2);
        }
    }
}
