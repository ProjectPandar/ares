#include "libslic3r/TriangleSelector.hpp"
#include "libslic3r/Geometry.hpp"
#include "libslic3r/AABBTreeIndirect.hpp"
#include <algorithm>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <vector>

namespace Slic3r {

TriangleMesh::TriangleMesh(const indexed_triangle_set &M) : its(M) {}

void VertexFaceIndex::create(const indexed_triangle_set &its)
{
    m_vertex_to_face_start.assign(its.vertices.size() + 1, 0);
    for (auto &face : its.indices) {
        ++m_vertex_to_face_start[face(0) + 1];
        ++m_vertex_to_face_start[face(1) + 1];
        ++m_vertex_to_face_start[face(2) + 1];
    }
    for (size_t i = 2; i < m_vertex_to_face_start.size(); ++i)
        m_vertex_to_face_start[i] += m_vertex_to_face_start[i - 1];
    m_vertex_faces_all.assign(m_vertex_to_face_start.back(), 0);
    for (size_t face_idx = 0; face_idx < its.indices.size(); ++face_idx) {
        auto &face = its.indices[face_idx];
        for (int i = 0; i < 3; ++i)
            m_vertex_faces_all[m_vertex_to_face_start[face(i)]++] = face_idx;
    }
    for (auto i = int(m_vertex_to_face_start.size()) - 1; i > 0; --i)
        m_vertex_to_face_start[i] = m_vertex_to_face_start[i - 1];
    m_vertex_to_face_start.front() = 0;
}

std::vector<Vec3i32> its_face_neighbors(const indexed_triangle_set &its)
{
    const std::vector<stl_triangle_vertex_indices> &indices = its.indices;
    if (indices.empty())
        return {};
    VertexFaceIndex vertex_triangles(its);
    constexpr int no_value = -1;
    std::vector<Vec3i32> neighbors(indices.size(), Vec3i32(no_value, no_value, no_value));
    for (size_t face_idx = 0; face_idx < indices.size(); ++face_idx) {
        Vec3i32 &neighbor = neighbors[face_idx];
        const stl_triangle_vertex_indices &triangle_indices = indices[face_idx];
        for (int edge_index = 0; edge_index < 3; ++edge_index) {
            int &neighbor_edge = neighbor[edge_index];
            if (neighbor_edge != no_value)
                continue;
            Vec2i32 edge_indices = its_triangle_edge(triangle_indices, edge_index);
            for (const size_t other_face : vertex_triangles[edge_indices[0]]) {
                if (other_face <= face_idx)
                    continue;
                const stl_triangle_vertex_indices &face_indices = indices[other_face];
                int vertex_index = its_triangle_vertex_index(face_indices, edge_indices[1]);
                if (vertex_index < 0)
                    continue;
                if (edge_indices[0] != face_indices[(vertex_index + 1) % 3])
                    continue;
                if (neighbors[other_face][vertex_index] != no_value)
                    continue;
                neighbor_edge = int(other_face);
                neighbors[other_face][vertex_index] = int(face_idx);
                break;
            }
        }
    }
    return neighbors;
}

std::vector<Vec3f> its_face_normals(const indexed_triangle_set &its)
{
    std::vector<Vec3f> normals;
    normals.reserve(its.indices.size());
    for (stl_triangle_vertex_indices face : its.indices)
        normals.push_back(its_face_normal(its, face));
    return normals;
}

void TriangleMesh::transform(const Transform3d &, bool) {}

namespace Geometry {
Vec3d Transformation::get_scaling_factor() const
{
    return Vec3d(1.0, 1.0, 1.0);
}
}

} // namespace Slic3r

struct PaintString {
    uint32_t triangle;
    const char *text;
    uint32_t length;
};

struct PaintPieces {
    float *vertices;
    uint32_t vertex_count;
    uint32_t *indices;
    int32_t *sources;
    uint32_t index_count;
};

extern "C" PaintPieces *texture_paint_strict_pieces(
    const float *vertices, uint32_t nv,
    const uint32_t *triangles, uint32_t nt,
    const PaintString *strings, uint32_t n_strings)
{
    using namespace Slic3r;
    indexed_triangle_set its;
    its.vertices.resize(nv);
    for (uint32_t i = 0; i < nv; ++i)
        its.vertices[i] = Vec3f(vertices[i * 3], vertices[i * 3 + 1], vertices[i * 3 + 2]);
    its.indices.reserve(nt);
    for (uint32_t i = 0; i < nt; ++i)
        its.indices.emplace_back(int(triangles[i * 3]), int(triangles[i * 3 + 1]), int(triangles[i * 3 + 2]));
    std::vector<PaintString> ordered(strings, strings + n_strings);
    std::sort(ordered.begin(), ordered.end(),
              [](const PaintString &a, const PaintString &b) { return a.triangle < b.triangle; });
    TriangleMesh mesh(its);
    TriangleSelector selector(mesh);
    TriangleSelector::TriangleSplittingData data;
    for (const PaintString &entry : ordered) {
        if (entry.length == 0)
            continue;
        data.triangles_to_split.emplace_back(int(entry.triangle), int(data.bitstream.size()));
        const size_t start = data.bitstream.size();
        for (uint32_t i = 0; i < entry.length; ++i) {
            const char ch = entry.text[entry.length - 1 - i];
            int dec = 0;
            if (ch >= '0' && ch <= '9')
                dec = int(ch - '0');
            else if (ch >= 'A' && ch <= 'F')
                dec = 10 + int(ch - 'A');
            else if (ch >= 'a' && ch <= 'f')
                dec = 10 + int(ch - 'a');
            for (int bit = 0; bit < 4; ++bit)
                data.bitstream.insert(data.bitstream.end(), bool(dec & (1 << bit)));
        }
        if (!data.update_used_states(start)) {
            data.bitstream.resize(start);
            data.triangles_to_split.pop_back();
        }
    }
    selector.deserialize(data, false);
    std::vector<int> source;
    indexed_triangle_set patch = selector.get_facets_strict(EnforcerBlockerType::ENFORCER, &source);
    PaintPieces *out = static_cast<PaintPieces *>(std::malloc(sizeof(PaintPieces)));
    out->vertex_count = uint32_t(patch.vertices.size());
    out->vertices = static_cast<float *>(std::malloc(sizeof(float) * 3 * patch.vertices.size()));
    for (size_t i = 0; i < patch.vertices.size(); ++i) {
        out->vertices[i * 3] = patch.vertices[i].x();
        out->vertices[i * 3 + 1] = patch.vertices[i].y();
        out->vertices[i * 3 + 2] = patch.vertices[i].z();
    }
    out->index_count = uint32_t(patch.indices.size());
    out->indices = static_cast<uint32_t *>(std::malloc(sizeof(uint32_t) * 3 * patch.indices.size()));
    out->sources = static_cast<int32_t *>(std::malloc(sizeof(int32_t) * patch.indices.size()));
    for (size_t i = 0; i < patch.indices.size(); ++i) {
        for (int k = 0; k < 3; ++k)
            out->indices[i * 3 + k] = uint32_t(patch.indices[i][k]);
        out->sources[i] = i < source.size() ? int32_t(source[i]) : 0;
    }
    return out;
}

extern "C" void texture_paint_free(PaintPieces *pieces)
{
    if (!pieces)
        return;
    std::free(pieces->vertices);
    std::free(pieces->indices);
    std::free(pieces->sources);
    std::free(pieces);
}


struct PaintTree {
    std::vector<Slic3r::Vec3f> vertices;
    std::vector<Slic3r::Vec3i32> indices;
    Slic3r::AABBTreeIndirect::Tree3f tree;
};

extern "C" PaintTree *texture_paint_tree_build(
    const float *vertices, uint32_t nv, const uint32_t *triangles, uint32_t nt)
{
    using namespace Slic3r;
    PaintTree *out = new PaintTree();
    out->vertices.resize(nv);
    for (uint32_t i = 0; i < nv; ++i)
        out->vertices[i] = Vec3f(vertices[i * 3], vertices[i * 3 + 1], vertices[i * 3 + 2]);
    out->indices.reserve(nt);
    for (uint32_t i = 0; i < nt; ++i)
        out->indices.emplace_back(int(triangles[i * 3]), int(triangles[i * 3 + 1]), int(triangles[i * 3 + 2]));
    out->tree = AABBTreeIndirect::build_aabb_tree_over_indexed_triangle_set(out->vertices, out->indices);
    return out;
}

extern "C" float texture_paint_tree_closest(
    const PaintTree *tree, const float *point, uint32_t *hit, float *foot)
{
    using namespace Slic3r;
    size_t hit_idx = 0;
    Vec3f hit_point = Vec3f::Zero();
    const Vec3f p(point[0], point[1], point[2]);
    const float d2 = AABBTreeIndirect::squared_distance_to_indexed_triangle_set(
        tree->vertices, tree->indices, tree->tree, p, hit_idx, hit_point);
    *hit = uint32_t(hit_idx);
    foot[0] = hit_point.x();
    foot[1] = hit_point.y();
    foot[2] = hit_point.z();
    return d2;
}

extern "C" int texture_paint_tree_any_in_radius(const PaintTree *tree, const float *point, float radius_sq)
{
    using namespace Slic3r;
    const Vec3f p(point[0], point[1], point[2]);
    float limit = radius_sq;
    return AABBTreeIndirect::is_any_triangle_in_radius(
               tree->vertices, tree->indices, tree->tree, p, limit)
        ? 1
        : 0;
}

extern "C" void texture_paint_tree_free(PaintTree *tree)
{
    delete tree;
}
