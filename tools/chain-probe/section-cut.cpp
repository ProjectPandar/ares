#include <algorithm>
#include <array>
#include <cassert>
#include <cfloat>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <fstream>
#include <iostream>
#include <iterator>
#include <limits>
#include <memory>
#include <optional>
#include <utility>
#include <vector>
#include <Eigen/Core>
#include <Eigen/Geometry>
#include <nlohmann/json.hpp>
#include "admesh/stl.h"
#include "libslic3r/libslic3r.h"
#include "libslic3r/AnyPtr.hpp"
#include "libslic3r/ClipperUtils.hpp"
#include "libslic3r/Color.hpp"
#include "libslic3r/CSGMesh/CSGMesh.hpp"
#include "libslic3r/CSGMesh/CSGMeshCopy.hpp"
#include "libslic3r/CSGMesh/SliceCSGMesh.hpp"
#include "libslic3r/CSGMesh/TriangleMeshAdapter.hpp"
#include "libslic3r/ExPolygon.hpp"
#include "libslic3r/Geometry.hpp"
#include "libslic3r/Point.hpp"
#include "libslic3r/Polygon.hpp"
#include "libslic3r/Tesselate.hpp"
#include "libslic3r/TriangleMesh.hpp"
#include "libslic3r/TriangleMeshSlicer.hpp"

// Stands in for slic3r/GUI/GLModel.hpp: stores what recalculate_triangles() hands over.
namespace Slic3r { namespace GUI {
class GLModel {
public:
    struct Geometry {
        enum class EPrimitiveType { Triangles };
        enum class EVertexLayout { P3N3 };
        struct Format { EPrimitiveType primitive{EPrimitiveType::Triangles}; EVertexLayout vertex_layout{EVertexLayout::P3N3}; };
        struct Vertex { Vec3f position{Vec3f::Zero()}; Vec3f normal{Vec3f::Zero()}; };
        Format format;
        std::vector<Vertex> vertices;
        std::vector<unsigned> indices;
        void reserve_vertices(size_t n) { vertices.reserve(n); }
        void reserve_indices(size_t n) { indices.reserve(n); }
        void add_vertex(const Vec3f& p, const Vec3f& n) { vertices.push_back({p, n}); }
        void add_triangle(unsigned a, unsigned b, unsigned c) { indices.push_back(a); indices.push_back(b); indices.push_back(c); }
        bool is_empty() const { return vertices.empty(); }
    };
    std::vector<Geometry> models;
    void init_from(Geometry&& g) { models.push_back(std::move(g)); }
};
}}
// MeshClipper keeps its result private.
#define private public
#include "section-cut-original.inc"
#undef private
using namespace Slic3r;
using namespace Slic3r::GUI;
using Json = nlohmann::json;

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    std::ifstream in(argv[1]);
    Json root; in >> root;
    for (const auto &c : root.at("cases")) {
        indexed_triangle_set its;
        for (const auto &v : c.at("vertices")) its.vertices.emplace_back(v[0].get<float>(), v[1].get<float>(), v[2].get<float>());
        for (const auto &t : c.at("triangles")) its.indices.emplace_back(t[0].get<int>(), t[1].get<int>(), t[2].get<int>());
        its.properties.resize(its.indices.size());
        Transform3d m = Transform3d::Identity();
        const auto &mv = c.at("matrix");
        for (int r = 0; r < 4; ++r) for (int col = 0; col < 4; ++col) m(r, col) = mv[r * 4 + col].get<double>();
        MeshClipper clipper;
        clipper.set_behaviour(true, 0);
        clipper.set_mesh(its);
        const auto &p = c.at("plane");
        Vec3d pn(p["normal"][0].get<double>(), p["normal"][1].get<double>(), p["normal"][2].get<double>());
        clipper.set_plane(ClippingPlane(pn, p["offset"].get<double>()));
        if (!c.at("limiting").is_null()) {
            const auto &l = c.at("limiting");
            Vec3d ln(l["normal"][0].get<double>(), l["normal"][1].get<double>(), l["normal"][2].get<double>());
            clipper.set_limiting_plane(ClippingPlane(ln, l["offset"].get<double>()));
        }
        clipper.set_transformation(Geometry::Transformation(m));
        clipper.recalculate_triangles();
        Json out = Json::object();
        out["name"] = c.at("name");
        Json mat = Json::array();
        if (clipper.m_result) {
            const auto &tm = clipper.m_result->trafo;
            for (int r = 0; r < 4; ++r) for (int col = 0; col < 4; ++col) mat.push_back(tm(r, col));
        }
        out["matrix"] = mat;
        Json islands = Json::array();
        if (clipper.m_result) for (const auto &isl : clipper.m_result->cut_islands) {
            Json contour = Json::array();
            for (const auto &pt : isl.expoly.contour.points) contour.push_back(Json::array({pt.x(), pt.y()}));
            Json holes = Json::array();
            for (const auto &h : isl.expoly.holes) { Json hp = Json::array(); for (const auto &pt : h.points) hp.push_back(Json::array({pt.x(), pt.y()})); holes.push_back(hp); }
            Json tris = Json::array();
            for (const auto &model : isl.model.models) {
                for (const auto &v : model.vertices) tris.push_back(Json::array({v.position.x(), v.position.y(), v.position.z()}));
            }
            islands.push_back(Json{{"contour", contour}, {"holes", holes}, {"triangles", tris}});
        }
        out["islands"] = islands;
        std::cout << out.dump() << "\n";
    }
}
