#include <Eigen/Core>
#include <Eigen/Geometry>
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <iostream>
#include <string>
#include <vector>

namespace Slic3r {
using Vec3f = Eigen::Matrix<float, 3, 1, Eigen::DontAlign>;
using Vec3d = Eigen::Matrix<double, 3, 1, Eigen::DontAlign>;
using Vec2f = Eigen::Matrix<float, 2, 1, Eigen::DontAlign>;
using Transform3d = Eigen::Transform<double, 3, Eigen::Affine>;
using Matrix3d = Eigen::Matrix3d;
using stl_vertex = Eigen::Matrix<float, 3, 1, Eigen::DontAlign>;
using stl_triangle_vertex_indices = Eigen::Matrix<int, 3, 1, Eigen::DontAlign>;
struct indexed_triangle_set {
    std::vector<stl_triangle_vertex_indices> indices;
    std::vector<stl_vertex> vertices;
};
enum class EnforcerBlockerType { NONE = 0, ENFORCER = 1, BLOCKER = 2 };
namespace UndoRedo { enum class SnapshotType { GizmoAction }; }
inline std::string _u8L(const char *s) { return s; }
struct Camera {
    enum class EType { Perspective, Ortho };
    Vec3d eye = Vec3d::Zero();
    Vec3d fwd = Vec3d(0, 0, -1);
    EType type = EType::Perspective;
    Vec3d get_position() const { return eye; }
    Vec3d get_dir_forward() const { return fwd; }
    EType get_type() const { return type; }
};
struct ClippingPlane { bool is_point_clipped(const Vec3d &) const { return false; } };
struct TriangleSelectorGUI {
    std::vector<int> facets;
    void reset() { facets.clear(); }
    void set_facet(int f, EnforcerBlockerType) { facets.push_back(f); }
    void request_update_render_data(bool) {}
};
struct Selection { int idx = 0; int get_instance_idx() const { return idx; } };
struct Geometry {
    struct Transformation {
        Transform3d m = Transform3d::Identity();
        Transformation() = default;
        explicit Transformation(const Transform3d &t) : m(t) {}
        Transform3d get_matrix() const { return m; }
        Transform3d get_rotation_matrix() const {
            Eigen::Matrix3d r = m.linear();
            Eigen::JacobiSVD<Eigen::Matrix3d> svd(r, Eigen::ComputeFullU | Eigen::ComputeFullV);
            Transform3d out = Transform3d::Identity();
            out.linear() = svd.matrixU() * svd.matrixV().transpose();
            return out;
        }
        Vec3d get_scaling_factor() const {
            Eigen::Matrix3d r = m.linear();
            Eigen::JacobiSVD<Eigen::Matrix3d> svd(r, Eigen::ComputeFullU | Eigen::ComputeFullV);
            return svd.singularValues();
        }
    };
};
constexpr double EPSILON = 1e-4;
struct wxBusyCursor {};
struct TriangleMesh {
    indexed_triangle_set its;
    TriangleMesh() = default;
    explicit TriangleMesh(const indexed_triangle_set &m) : its(m) {}
    const indexed_triangle_set &get_its() const { return its; }
};
struct ModelInstance {
    Geometry::Transformation trafo;
    const Geometry::Transformation &get_transformation() const { return trafo; }
};
struct ModelObject { std::vector<ModelInstance *> instances; };
struct MeshView { const indexed_triangle_set &its; };
struct ModelVolume {
    indexed_triangle_set its;
    Transform3d mat = Transform3d::Identity();
    MeshView mesh() const { return {its}; }
    Transform3d get_matrix() const { return mat; }
};
struct AABBMesh {
    struct hit_result {
        Vec3d p = Vec3d::Zero(), n = Vec3d::Zero();
        Vec3d position() const { return p; }
        Vec3d normal() const { return n; }
    };
    const TriangleMesh *mesh = nullptr;
    double eps = 1e-6;
    explicit AABBMesh(const TriangleMesh &m, bool calculate_epsilon) : mesh(&m) {
        if (calculate_epsilon) {
            const auto &its = m.its;
            if (!its.indices.empty()) {
                double total = 0;
                for (const auto &t : its.indices) {
                    const Vec3d a = its.vertices[t[0]].cast<double>();
                    const Vec3d b = its.vertices[t[1]].cast<double>();
                    const Vec3d c = its.vertices[t[2]].cast<double>();
                    total += (b - a).norm() + (c - a).norm() + (c - b).norm();
                }
                float l = float(total / (3.0 * double(its.indices.size())));
                if (l > 0) eps = 0.000001 * double(l) * double(l);
            }
        }
    }
    static bool tri(const Vec3d &orig, const Vec3d &dir, const Vec3d &v0, const Vec3d &v1, const Vec3d &v2, double eps, double &t) {
        const Vec3d e1 = v1 - v0, e2 = v2 - v0;
        const Vec3d pvec = dir.cross(e2);
        const double det = e1.dot(pvec);
        if (det > eps) {
            const Vec3d tvec = orig - v0;
            const double u = tvec.dot(pvec);
            if (u < 0 || u > det) return false;
            const Vec3d qvec = tvec.cross(e1);
            const double v = dir.dot(qvec);
            if (v < 0 || u + v > det) return false;
        } else if (det < -eps) {
            const Vec3d tvec = orig - v0;
            const double u = tvec.dot(pvec);
            if (u > 0 || u < det) return false;
            const Vec3d qvec = tvec.cross(e1);
            const double v = dir.dot(qvec);
            if (v > 0 || u + v < det) return false;
        } else return false;
        t = e2.dot((orig - v0).cross(e1)) / det;
        return true;
    }
    std::vector<hit_result> query_ray_hits(const Vec3d &s, const Vec3d &dir) const {
        std::vector<hit_result> hits;
        const auto &its = mesh->its;
        for (const auto &t : its.indices) {
            const Vec3d a = its.vertices[t[0]].cast<double>();
            const Vec3d b = its.vertices[t[1]].cast<double>();
            const Vec3d c = its.vertices[t[2]].cast<double>();
            double tt = 0;
            if (tri(s, dir, a, b, c, eps, tt) && tt > 0.0) {
                hit_result h;
                h.p = s + dir * tt;
                h.n = (b - a).cross(c - a).normalized();
                hits.push_back(h);
            }
        }
        std::sort(hits.begin(), hits.end(), [&](const hit_result &x, const hit_result &y) {
            return (x.p - s).norm() < (y.p - s).norm();
        });
        return hits;
    }
};
struct MeshRaycaster {
    AABBMesh m_emesh;
    explicit MeshRaycaster(const TriangleMesh &m) : m_emesh(m, true) {}
    std::vector<unsigned> get_unobscured_idxs(const Geometry::Transformation &trafo, const Camera &camera,
                                              const std::vector<Vec3f> &points, const ClippingPlane *clipping_plane) const {
        #include "oracle-unobscured.inc"
    }
};
struct GizmoC {
    struct SelInfo { ModelObject *obj = nullptr; ModelObject *model_object() const { return obj; } };
    struct RC { std::vector<const MeshRaycaster *> rs; const std::vector<const MeshRaycaster *> &raycasters() const { return rs; } };
    struct OC { const ClippingPlane *get_clipping_plane() const { return nullptr; } };
    SelInfo si; RC rc; OC oc;
    const SelInfo *selection_info() const { return &si; }
    const RC *raycaster() const { return &rc; }
    const OC *object_clipper() const { return &oc; }
};
struct GizmoParent {
    Selection sel;
    const Selection &get_selection() const { return sel; }
    void set_as_dirty() const {}
};
struct Plater {
    Camera cam;
    Camera &get_camera() { return cam; }
    struct TakeSnapshot { TakeSnapshot(Plater *, const std::string &, UndoRedo::SnapshotType) {} };
};
struct wxGetAppT { Plater *plater() { static Plater p; return &p; } };
wxGetAppT &wxGetApp();
Plater &plater_instance() { return *wxGetApp().plater(); }
bool project_uv_projective(const std::array<float, 12> &, const Vec3f &, Vec2f &) { return false; }
struct GLGizmoTextureDisplacement {
    GizmoC *m_c = nullptr;
    GizmoParent m_parent;
    std::vector<TriangleSelectorGUI *> m_triangle_selectors;
    ModelVolume *owner = nullptr;
    std::vector<ModelVolume *> parts;
    const ModelVolume *texture_volume() const { return owner; }
    std::vector<ModelVolume *> texture_parts() const { return parts; }
    void update_model_object() {}
    int select_visible_faces(const std::array<float, 12> *uv_clip) {
        #include "oracle-visible.inc"
    }
};
} // namespace Slic3r
namespace Slic3r { wxGetAppT &wxGetApp() { static wxGetAppT app; return app; } }
using namespace Slic3r;
static uint32_t u32(std::istream &in) { uint32_t v = 0; in.read(reinterpret_cast<char *>(&v), 4); return v; }
static float f32(std::istream &in) { float v = 0; in.read(reinterpret_cast<char *>(&v), 4); return v; }
static double f64(std::istream &in) { double v = 0; in.read(reinterpret_cast<char *>(&v), 8); return v; }
int main(int argc, char **argv) {
    if (argc != 3) return 2;
    std::ifstream in(argv[1], std::ios::binary);
    std::ofstream out(argv[2], std::ios::binary);
    uint32_t nparts = u32(in);
    std::vector<ModelVolume> volumes(nparts);
    std::vector<TriangleMesh> meshes;
    std::vector<MeshRaycaster *> raycasters;
    meshes.reserve(nparts);
    raycasters.reserve(nparts);
    std::vector<TriangleSelectorGUI *> selectors(nparts);
    for (uint32_t p = 0; p < nparts; ++p) {
        uint32_t nv = u32(in), nt = u32(in);
        volumes[p].its.vertices.resize(nv);
        for (auto &v : volumes[p].its.vertices) for (int k = 0; k < 3; ++k) v[k] = f32(in);
        volumes[p].its.indices.resize(nt);
        for (auto &t : volumes[p].its.indices) for (int k = 0; k < 3; ++k) t[k] = int(u32(in));
        Transform3d m;
        for (int r = 0; r < 4; ++r) for (int c = 0; c < 4; ++c) m(r, c) = f64(in);
        volumes[p].mat = m;
        meshes.emplace_back(volumes[p].its);
        raycasters.push_back(new MeshRaycaster(meshes.back()));
        selectors[p] = new TriangleSelectorGUI();
    }
    ModelInstance inst;
    for (int r = 0; r < 4; ++r) for (int c = 0; c < 4; ++c) inst.trafo.m(r, c) = f64(in);
    ModelObject mo;
    mo.instances.push_back(&inst);
    Camera cam;
    for (int k = 0; k < 3; ++k) cam.eye[k] = f64(in);
    for (int k = 0; k < 3; ++k) cam.fwd[k] = f64(in);
    cam.type = u32(in) ? Camera::EType::Ortho : Camera::EType::Perspective;
    uint32_t inst_idx = u32(in);
    uint32_t mode = u32(in);
    GLGizmoTextureDisplacement g;
    GizmoC c;
    c.si.obj = &mo;
    c.rc.rs.assign(raycasters.begin(), raycasters.end());
    g.m_c = &c;
    g.m_parent.sel.idx = int(inst_idx);
    g.m_triangle_selectors = selectors;
    g.owner = &volumes[0];
    for (auto &v : volumes) g.parts.push_back(&v);
    plater_instance().cam = cam;
    int visible = 0;
    if (mode == 0) visible = g.select_visible_faces(nullptr);
    uint32_t np = nparts;
    out.write(reinterpret_cast<const char *>(&np), 4);
    for (uint32_t p = 0; p < nparts; ++p) {
        std::vector<uint32_t> f = {};
        for (int x : selectors[p]->facets) f.push_back(uint32_t(x));
        std::sort(f.begin(), f.end());
        uint32_t n = uint32_t(f.size());
        out.write(reinterpret_cast<const char *>(&n), 4);
        for (uint32_t x : f) out.write(reinterpret_cast<const char *>(&x), 4);
    }
    return 0;
}
