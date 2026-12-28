#include "libslic3r/TriangleMesh.hpp"
#include <algorithm>
namespace Slic3r {
static std::vector<Vec3i32> create_neighbors(const indexed_triangle_set &its) {
    const auto &indices = its.indices;
    if (indices.empty()) return {};
    std::vector<std::vector<size_t>> vertex_faces(its.vertices.size());
    for (size_t f = 0; f < indices.size(); ++f)
        for (int k = 0; k < 3; ++k) vertex_faces[indices[f][k]].push_back(f);
    std::vector<Vec3i32> neighbors(indices.size(), Vec3i32(-1, -1, -1));
    for (size_t face_idx = 0; face_idx < indices.size(); ++face_idx) {
        Vec3i32 &neighbor = neighbors[face_idx];
        const auto &tri = indices[face_idx];
        for (int edge_index = 0; edge_index < 3; ++edge_index) {
            if (neighbor[edge_index] != -1) continue;
            int edge0 = tri[edge_index];
            int edge1 = tri[(edge_index + 1) % 3];
            for (size_t other_face : vertex_faces[edge0]) {
                if (other_face <= face_idx) continue;
                const auto &ft = indices[other_face];
                int vertex_index = -1;
                for (int k = 0; k < 3; ++k) if (ft[k] == edge1) { vertex_index = k; break; }
                if (vertex_index < 0) continue;
                if (edge0 != ft[(vertex_index + 1) % 3]) continue;
                if (neighbors[other_face][vertex_index] != -1) continue;
                neighbor[edge_index] = int(other_face);
                neighbors[other_face][vertex_index] = int(face_idx);
                break;
            }
        }
    }
    return neighbors;
}
std::vector<Vec3i32> its_face_neighbors(const indexed_triangle_set &its) { return create_neighbors(its); }
std::vector<Vec3i32> its_face_neighbors_par(const indexed_triangle_set &its) { return create_neighbors(its); }
std::vector<Vec3f> its_face_normals(const indexed_triangle_set &its) {
    std::vector<Vec3f> normals; normals.reserve(its.indices.size());
    for (auto face : its.indices) normals.push_back(its_face_normal(its, face));
    return normals;
}
}
