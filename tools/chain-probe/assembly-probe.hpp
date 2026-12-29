// Stubs for the exact 2.5.5 GLGizmoMeasure action methods compiled into the probe.
#pragma once
#include "libslic3r/Measure.hpp"
#include "libslic3r/Geometry.hpp"
#include "libslic3r/TriangleMesh.hpp"
#include <Eigen/Geometry>
#include <algorithm>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <vector>

namespace Slic3r {
namespace UndoRedo { enum class SnapshotType { GizmoAction }; }
namespace GUI {
class GLVolume {
public:
    Geometry::Transformation inst, vol;
    Geometry::Transformation model_inst, model_vol;
    int obj = 0, inst_i = 0, vol_i = 0;
    bool auto_drop = true;
    const indexed_triangle_set *mesh = nullptr;
    struct { int object_id = 0; } composite_id;
    int object_idx() const { return obj; }
    int instance_idx() const { return inst_i; }
    int volume_idx() const { return vol_i; }
    const Geometry::Transformation &get_instance_transformation() const { return inst; }
    void set_instance_transformation(const Geometry::Transformation &t) { inst = t; }
    void set_instance_transformation(const Transform3d &t) { inst.set_matrix(t); }
    const Geometry::Transformation &get_volume_transformation() const { return vol; }
    void set_volume_transformation(const Geometry::Transformation &t) { vol = t; }
    void set_volume_transformation(const Transform3d &t) { vol.set_matrix(t); }
    Vec3d get_instance_offset() const { return inst.get_offset(); }
    void set_instance_offset(const Vec3d &o) { inst.set_offset(o); }
    Vec3d get_volume_offset() const { return vol.get_offset(); }
    void set_volume_offset(const Vec3d &o) { vol.set_offset(o); }
    void set_instance_rotation(const Vec3d &r) { inst.set_rotation(r); }
    Transform3d world_matrix() const { return inst.get_matrix() * vol.get_matrix(); }
};

class Selection {
public:
    enum EMode { Instance, Volume };
    std::vector<GLVolume *> *volumes = nullptr;
    EMode mode = Instance;
    bool valid = true;
    void setup_cache() {}
    void set_mode(EMode m) { mode = m; }
    void set_bounding_boxes_dirty() {}
    void translate(unsigned obj, unsigned inst, const Vec3d &d) {
        if (!valid || !volumes) return;
        for (GLVolume *v : *volumes)
            if (v->obj == (int) obj && v->inst_i == (int) inst)
                v->set_instance_offset(v->get_instance_offset() + d);
    }
    void translate(unsigned obj, unsigned inst, unsigned vol, const Vec3d &d, bool local = false) {
        if (!valid || !volumes) return;
        for (GLVolume *v : *volumes)
            if (v->obj == (int) obj && v->inst_i == (int) inst && v->vol_i == (int) vol) {
                Vec3d ld = d;
                if (!local) ld = v->get_instance_transformation().get_matrix_no_offset().inverse() * d;
                v->set_volume_offset(v->get_volume_offset() + ld);
            }
    }
    void rotate(unsigned obj, unsigned inst, const Transform3d &t) {
        if (!valid || !volumes) return;
        for (GLVolume *v : *volumes)
            if (v->obj == (int) obj && v->inst_i == (int) inst)
                v->set_instance_transformation(t);
    }
    void rotate(unsigned obj, unsigned inst, unsigned vol, const Transform3d &t) {
        if (!valid || !volumes) return;
        for (GLVolume *v : *volumes)
            if (v->obj == (int) obj && v->inst_i == (int) inst && v->vol_i == (int) vol)
                v->set_volume_transformation(t);
    }
};

struct Parent {
    Selection selection;
    Selection &get_selection() { return selection; }
};

struct PlaterMock;
static const float PROBE_SINKING_Z_THRESHOLD = -0.001f;

struct CanvasMock {
    Parent *parent = nullptr;
    std::vector<GLVolume *> *volumes = nullptr;
    static double min_z(const std::vector<GLVolume *> *vs, int obj, int inst, bool model) {
        double mz = 1e300;
        for (GLVolume *v : *vs) {
            if (v->obj != obj || v->inst_i != inst || !v->mesh) continue;
            Transform3d m = (model ? v->model_inst.get_matrix() * v->model_vol.get_matrix()
                                   : v->world_matrix());
            for (const Vec3f &p : v->mesh->vertices) {
                Vec3d q = m * p.cast<double>();
                mz = std::min(mz, q.z());
            }
        }
        return mz == 1e300 ? 0.0 : mz;
    }
    void finish(const std::string &snapshot_type, bool rotate) {
        (void) snapshot_type;
        if (!volumes) return;
        std::map<std::pair<int, int>, double> before;
        for (GLVolume *v : *volumes) before[{v->obj, v->inst_i}] =
            min_z(volumes, v->obj, v->inst_i, true);
        std::vector<std::pair<int, int>> done;
        for (GLVolume *v : *volumes) {
            std::pair<int, int> key{v->obj, v->inst_i};
            if (std::find(done.begin(), done.end(), key) == done.end()) done.push_back(key);
        }
        for (auto [obj, inst] : done) {
            double shift = min_z(volumes, obj, inst, false);
            double mzb = before[{obj, inst}];
            if (auto_drop_allowed(obj, inst) &&
                (mzb >= PROBE_SINKING_Z_THRESHOLD || shift > PROBE_SINKING_Z_THRESHOLD) &&
                shift != 0.0f) {
                parent->get_selection().translate((unsigned) obj, (unsigned) inst, Vec3d(0.0, 0.0, -shift));
            }
            (void) rotate;
        }
        for (GLVolume *v : *volumes) {
            v->model_inst = v->inst;
            v->model_vol = v->vol;
        }
    }
    bool auto_drop_allowed(int obj, int inst) const {
        for (GLVolume *v : *volumes)
            if (v->obj == obj && v->inst_i == inst) return v->auto_drop;
        return false;
    }
    void do_rotate(const std::string &snapshot_type) { finish(snapshot_type, true); }
    void do_move(const std::string &snapshot_type, bool force_volume_move = false) {
        (void) force_volume_move;
        finish(snapshot_type, false);
    }
};

struct PlaterMock {
    CanvasMock canvas;
    Parent *parent = nullptr;
    std::vector<std::string> snapshots;
    void take_snapshot(const char *name, UndoRedo::SnapshotType = UndoRedo::SnapshotType::GizmoAction) {
        snapshots.push_back(name ? name : "");
    }
    CanvasMock *canvas3D() { return &canvas; }
};
inline PlaterMock &plater() { static PlaterMock p; return p; }
struct AppMock { PlaterMock *plater() { return &GUI::plater(); } };
inline AppMock &wxGetApp() { static AppMock a; return a; }

class GLGizmoMeasure {
public:
    struct Item {
        bool is_center = false;
        std::optional<Measure::SurfaceFeature> source;
        std::optional<Measure::SurfaceFeature> feature;
    };
    struct SelectedFeatures { Item first, second; };
    struct CircleCache {
        int inv_zoom = 0;
        struct Last { void reset() {} } last_circle_feature;
    };
    SelectedFeatures m_selected_features;
    Measure::AssemblyAction m_assembly_action;
    std::vector<GLVolume *> m_hit_different_volumes;
    std::vector<GLVolume *> m_hit_order_volumes;
    Parent m_parent;
    int m_pending_scale = 0;
    bool m_set_center_coincidence = false;
    std::map<GLVolume *, Transform3d> m_mesh_measure_transform;
    CircleCache m_feature_circle_first, m_feature_circle_second;

    Measure::Measuring *get_measuring_of_mesh(GLVolume *v, Transform3d &tran) {
        auto it = m_mesh_measure_transform.find(v);
        if (it == m_mesh_measure_transform.end()) return nullptr;
        tran = v->world_matrix();
        return nullptr;
    }
    void register_single_mesh_pick() {}
    void update_world_plane_features(Measure::Measuring *, Measure::SurfaceFeature &) {}
    void update_feature_by_tran(Measure::SurfaceFeature &feature) {
        if (!feature.volume) return;
        auto volume = static_cast<GLVolume *>(feature.volume);
        Transform3d tran;
        Measure::Measuring *cur_measuring = get_measuring_of_mesh(volume, tran);
        if (!feature.origin_surface_feature) return;
        feature.clone(*feature.origin_surface_feature);
        feature.translate(tran * m_mesh_measure_transform.at(volume).inverse());
        if (feature.get_type() == Measure::SurfaceFeatureType::Circle) {
            m_feature_circle_first.last_circle_feature.reset();
            m_feature_circle_first.inv_zoom = 0;
            m_feature_circle_second.last_circle_feature.reset();
            m_feature_circle_second.inv_zoom = 0;
        }
        if (feature.get_type() == Measure::SurfaceFeatureType::Plane && cur_measuring)
            update_world_plane_features(cur_measuring, feature);
    }
    void set_distance(bool same_model_object, const Vec3d &displacement, bool take_shot = true);
    void set_to_parallel(bool same_model_object, bool take_shot = true, bool is_anti_parallel = false);
    void set_to_reverse_rotation(bool same_model_object, int feature_index);
    void set_to_around_center_of_faces(bool same_model_object, float rotate_degree);
    void set_to_center_coincidence(bool same_model_object);
    void set_parallel_distance(bool same_model_object, float dist);
};
} // namespace GUI
} // namespace Slic3r
