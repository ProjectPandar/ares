#include "libslic3r/Measure.hpp"
#include "assembly-probe.hpp"
#include "libslic3r/TriangleMesh.hpp"
#include "libslic3r/Point.hpp"
#include <Eigen/Geometry>
#include <nlohmann/json.hpp>
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <iostream>
#include <map>
#include <optional>
#include <memory>
#include <string>
#include <vector>

using namespace Slic3r;
using Json = nlohmann::json;

static uint64_t parse_bits(const std::string &s, size_t digits)
{
    std::string t = s.substr(0, 2) == "0x" ? s.substr(2) : s;
    if (t.size() > digits)
        throw std::runtime_error("bits string too long: " + s);
    return std::stoull(t, nullptr, 16);
}

static uint32_t parse_u32(const std::string &s) { return static_cast<uint32_t>(parse_bits(s, 8)); }
static uint64_t parse_u64(const std::string &s) { return parse_bits(s, 16); }

static double double_from_bits(uint64_t bits)
{
    double v;
    std::memcpy(&v, &bits, sizeof(v));
    return v;
}

static float float_from_bits(uint32_t bits)
{
    float v;
    std::memcpy(&v, &bits, sizeof(v));
    return v;
}

static uint64_t double_bits(double v)
{
    uint64_t bits;
    std::memcpy(&bits, &v, sizeof(bits));
    return bits;
}

static uint32_t float_bits(float v)
{
    uint32_t bits;
    std::memcpy(&bits, &v, sizeof(bits));
    return bits;
}

static std::string double_hex(double v)
{
    if (std::isnan(v))
        return "nan";
    if (std::isinf(v))
        return v > 0 ? "inf" : "-inf";
    char buf[32];
    std::snprintf(buf, sizeof(buf), "0x%016llx", static_cast<unsigned long long>(double_bits(v)));
    return buf;
}

static std::string float_hex(float v)
{
    if (std::isnan(v))
        return "nan";
    if (std::isinf(v))
        return v > 0 ? "inf" : "-inf";
    char buf[32];
    std::snprintf(buf, sizeof(buf), "0x%08x", float_bits(v));
    return buf;
}

static double parse_double(const Json &j)
{
    if (j.is_string())
        return double_from_bits(parse_u64(j.get<std::string>()));
    return j.get<double>();
}

static Json vec3_json(const Vec3d &v)
{
    return Json::array({double_hex(v.x()), double_hex(v.y()), double_hex(v.z())});
}

static Vec3d vec3_from_json(const Json &j)
{
    if (!j.is_array() || j.size() != 3)
        throw std::runtime_error("expected vec3");
    return Vec3d(parse_double(j[0]), parse_double(j[1]), parse_double(j[2]));
}

static Transform3d transform_from_json(const Json &j)
{
    if (!j.is_array() || j.size() != 16)
        throw std::runtime_error("expected 16 matrix entries");
    Eigen::Matrix4d m;
    for (int r = 0; r < 4; ++r)
        for (int c = 0; c < 4; ++c)
            m(r, c) = parse_double(j[r * 4 + c]);
    Transform3d t;
    t.matrix() = m;
    return t;
}

static Json feature_json(const Measure::SurfaceFeature &f)
{
    auto type = f.get_type();
    Json out = Json::object();
    out["t"] = static_cast<int>(type);
    switch (type) {
    case Measure::SurfaceFeatureType::Point: {
        out["p1"] = vec3_json(f.get_point());
        out["p2"] = vec3_json(Vec3d::Zero());
        out["p3"] = nullptr;
        out["v"] = double_hex(f.get_value());
        break;
    }
    case Measure::SurfaceFeatureType::Edge: {
        auto [a, b] = f.get_edge();
        out["p1"] = vec3_json(a);
        out["p2"] = vec3_json(b);
        auto extra = f.get_extra_point();
        out["p3"] = extra ? Json(vec3_json(*extra)) : Json(nullptr);
        out["v"] = double_hex(f.get_value());
        break;
    }
    case Measure::SurfaceFeatureType::Circle: {
        auto [c, r, n] = f.get_circle();
        out["p1"] = vec3_json(c);
        out["p2"] = vec3_json(n);
        out["p3"] = nullptr;
        out["v"] = double_hex(r);
        break;
    }
    case Measure::SurfaceFeatureType::Plane: {
        auto [idx, n, o] = f.get_plane();
        (void)idx;
        out["p1"] = vec3_json(n);
        out["p2"] = vec3_json(o);
        out["p3"] = nullptr;
        out["v"] = double_hex(f.get_value());
        break;
    }
    default: {
        out["p1"] = vec3_json(Vec3d::Zero());
        out["p2"] = vec3_json(Vec3d::Zero());
        out["p3"] = nullptr;
        out["v"] = double_hex(f.get_value());
        break;
    }
    }
    return out;
}

static Json dist_json(const std::optional<Measure::DistAndPoints> &d)
{
    if (!d.has_value())
        return nullptr;
    return Json{{"dist", double_hex(d->dist)}, {"from", vec3_json(d->from)}, {"to", vec3_json(d->to)}};
}

static Json measure_json(const Measure::MeasurementResult &m)
{
    Json out = Json::object();
    if (m.angle.has_value()) {
        const auto &a = *m.angle;
        out["angle"] = Json{{"angle", double_hex(a.angle)},
                            {"center", vec3_json(a.center)},
                            {"e1", Json::array({vec3_json(a.e1.first), vec3_json(a.e1.second)})},
                            {"e2", Json::array({vec3_json(a.e2.first), vec3_json(a.e2.second)})},
                            {"radius", double_hex(a.radius)},
                            {"coplanar", a.coplanar}};
    } else {
        out["angle"] = nullptr;
    }
    out["distance_infinite"] = dist_json(m.distance_infinite);
    out["distance_strict"] = dist_json(m.distance_strict);
    out["distance_xyz"] = m.distance_xyz ? Json(vec3_json(*m.distance_xyz)) : Json(nullptr);
    return out;
}

static Json assembly_json(const Measure::AssemblyAction &a)
{
    return Json{{"can_set_to_parallel", a.can_set_to_parallel},
                {"can_set_to_center_coincidence", a.can_set_to_center_coincidence},
                {"can_set_feature_1_reverse_rotation", a.can_set_feature_1_reverse_rotation},
                {"can_set_feature_2_reverse_rotation", a.can_set_feature_2_reverse_rotation},
                {"can_around_center_of_faces", a.can_around_center_of_faces},
                {"has_parallel_distance", a.has_parallel_distance},
                {"parallel_distance", a.has_parallel_distance ? float_hex(a.parallel_distance) : std::string("0x00000000")},
                {"angle_radian", float_hex(a.angle_radian)}};
}

static bool pair_type_selected(const Json &pair_types, Measure::SurfaceFeatureType a, Measure::SurfaceFeatureType b)
{
    if (pair_types.is_string()) {
        if (pair_types.get<std::string>() == "all")
            return true;
        return false;
    }
    int lo = std::min(static_cast<int>(a), static_cast<int>(b));
    int hi = std::max(static_cast<int>(a), static_cast<int>(b));
    for (const auto &entry : pair_types) {
        int x = entry[0].get<int>();
        int y = entry[1].get<int>();
        if (std::min(x, y) == lo && std::max(x, y) == hi)
            return true;
    }
    return false;
}

static Json run_fixture(const Json &spec)
{
    indexed_triangle_set its;
    for (const auto &v : spec.at("vertices")) {
        if (!v.is_array() || v.size() != 3)
            throw std::runtime_error("bad vertex");
        its.vertices.emplace_back(float_from_bits(parse_u32(v[0].get<std::string>())),
                                  float_from_bits(parse_u32(v[1].get<std::string>())),
                                  float_from_bits(parse_u32(v[2].get<std::string>())));
    }
    for (const auto &t : spec.at("indices")) {
        if (!t.is_array() || t.size() != 3)
            throw std::runtime_error("bad triangle");
        its.indices.emplace_back(t[0].get<int32_t>(), t[1].get<int32_t>(), t[2].get<int32_t>());
    }
    its.properties.resize(its.indices.size());

    std::map<std::string, Transform3d> transforms;
    transforms["identity"] = Transform3d::Identity();
    if (spec.contains("transforms")) {
        for (const auto &item : spec.at("transforms").items())
            transforms[item.key()] = transform_from_json(item.value());
    }

    Measure::Measuring measuring(its);
    Json out = Json::object();
    out["name"] = spec.value("name", "");
    const int num_planes = measuring.get_num_of_planes();
    out["num_planes"] = num_planes;

    std::vector<std::vector<Measure::SurfaceFeature>> local_features;
    Json planes = Json::array();
    for (int p = 0; p < num_planes; ++p) {
        const auto &facets = measuring.get_plane_triangle_indices(p);
        const auto &features = measuring.get_plane_features(static_cast<unsigned int>(p));
        local_features.emplace_back(features.begin(), features.end());
        Json fj = Json::array();
        for (const auto &f : features)
            fj.push_back(feature_json(f));
        planes.push_back(Json{{"facets", facets}, {"features", fj}});
    }
    out["planes"] = planes;

    Json clicks = Json::array();
    if (spec.contains("clicks")) {
        for (const auto &click : spec.at("clicks")) {
            size_t face = click.at("face").get<size_t>();
            Vec3d point = vec3_from_json(click.at("point"));
            bool only_plane = click.value("only_select_plane", false);
            std::string tname = click.value("transform", "identity");
            auto found = measuring.get_feature(face, point, transforms.at(tname), only_plane);
            clicks.push_back(found ? feature_json(*found) : Json(nullptr));
        }
    }
    out["clicks"] = clicks;

    Json tjson = Json::object();
    const Json pair_types = spec.contains("pairs") ? spec.at("pairs") : Json("none");
    for (const auto &[tname, tran] : transforms) {
        std::vector<Measure::SurfaceFeature> world;
        for (int p = 0; p < num_planes; ++p) {
            for (Measure::SurfaceFeature f : local_features[p]) {
                if (f.get_type() == Measure::SurfaceFeatureType::Plane) {
                    auto [idx, n, o] = f.get_plane();
                    (void)n;
                    (void)o;
                    f.world_tran = tran;
                    f.plane_indices = const_cast<std::vector<int> *>(&measuring.get_plane_triangle_indices(idx));
                    auto wf = std::make_shared<std::vector<Measure::SurfaceFeature>>();
                    for (Measure::SurfaceFeature pf : local_features[p]) {
                        pf.translate(tran);
                        wf->push_back(std::move(pf));
                    }
                    f.world_plane_features = wf;
                }
                f.translate(tran);
                world.push_back(std::move(f));
            }
        }
        Json wfeatures = Json::array();
        for (const auto &f : world)
            wfeatures.push_back(feature_json(f));

        Json pairs = Json::array();
        if (!pair_types.is_null()) {
            const bool any = pair_types.is_string() && pair_types.get<std::string>() == "all";
            bool none = pair_types.is_string() && pair_types.get<std::string>() == "none";
            if (!none) {
                for (size_t i = 0; i < world.size(); ++i) {
                    for (size_t j = i; j < world.size(); ++j) {
                        if (!any && !pair_type_selected(pair_types, world[i].get_type(), world[j].get_type()))
                            continue;
                        auto m0 = Measure::get_measurement(world[i], world[j], false);
                        auto m1 = Measure::get_measurement(world[i], world[j], true);
                        auto can = Measure::can_set_xyz_distance(world[i], world[j]);
                        auto act = Measure::get_assembly_action(world[i], world[j]);
                        pairs.push_back(Json{{"a", i},
                                             {"b", j},
                                             {"xyz", can},
                                             {"assembly", assembly_json(act)},
                                             {"m_false", measure_json(m0)},
                                             {"m_true", measure_json(m1)}});
                    }
                }
            }
        }
        tjson[tname] = Json{{"features", wfeatures}, {"pairs", pairs}};
    }
    out["transforms"] = tjson;
    Json actions_out = Json::array();
    if (spec.contains("actions")) {
        for (const auto &act : spec.at("actions")) {
            GUI::GLVolume va, vb;
            bool same = act.value("same_object", false);
            std::string ia = act.value("inst_a", "identity"), ib = act.value("inst_b", "identity");
            std::string oa = act.value("vol_a", "identity"), ob = act.value("vol_b", "identity");
            va.obj = 0; va.inst_i = 0; va.vol_i = 0;
            vb.obj = same ? 0 : 1; vb.inst_i = 0; vb.vol_i = 1;
            va.composite_id.object_id = va.obj; vb.composite_id.object_id = vb.obj;
            va.inst = Geometry::Transformation(transforms.at(ia));
            vb.inst = Geometry::Transformation(transforms.at(ib));
            va.vol = Geometry::Transformation(transforms.at(oa));
            vb.vol = Geometry::Transformation(transforms.at(ob));
            va.model_inst = va.inst; va.model_vol = va.vol;
            vb.model_inst = vb.inst; vb.model_vol = vb.vol;
            va.mesh = &its; vb.mesh = &its;
            std::vector<GUI::GLVolume *> vols{&va, &vb};
            GUI::Parent parent;
            parent.selection.volumes = &vols;
            GUI::plater().parent = &parent;
            GUI::plater().canvas.volumes = &vols;
            GUI::plater().canvas.parent = &parent;
            GUI::plater().snapshots.clear();
            GUI::GLGizmoMeasure gizmo;
            gizmo.m_parent = parent;
            int pa = act.value("plane_a", 0), pb = act.value("plane_b", 0);
            auto local_plane = [&](const char *face_key, int p) {
                if (!act.contains(face_key)) return local_features.at(p).back();
                auto found = measuring.get_feature(act.at(face_key).get<size_t>(), Vec3d::Zero(), Transform3d::Identity(), true);
                if (!found.has_value()) throw std::runtime_error("no plane feature on face");
                return *found;
            };
            auto make_feature = [&](GUI::GLVolume *v, Measure::SurfaceFeature local) {
                Transform3d world = v->world_matrix();
                Transform3d base = Transform3d::Identity();
                base.linear() = world.linear();
                Measure::SurfaceFeature origin = local;
                origin.translate(base);
                Measure::SurfaceFeature f = local;
                f.translate(world);
                f.volume = v;
                f.origin_surface_feature = std::make_shared<Measure::SurfaceFeature>(origin);
                f.world_tran = world;
                gizmo.m_mesh_measure_transform[v] = base;
                return f;
            };
            auto make_point = [&](GUI::GLVolume *v, const Json &pt) {
                Vec3d wp = vec3_from_json(pt);
                Transform3d world = v->world_matrix();
                Transform3d base = Transform3d::Identity();
                base.linear() = world.linear();
                Vec3d raw = world.inverse() * wp;
                Vec3d origin_pt = base * raw;
                Measure::SurfaceFeature origin(origin_pt);
                Measure::SurfaceFeature f(wp);
                f.volume = v;
                f.origin_surface_feature = std::make_shared<Measure::SurfaceFeature>(origin);
                f.world_tran = world;
                gizmo.m_mesh_measure_transform[v] = base;
                return f;
            };
            bool points = act.contains("point_a");
            auto fa = points ? make_point(&va, act.at("point_a")) : make_feature(&va, local_plane("face_a", pa));
            auto fb = points ? make_point(&vb, act.at("point_b")) : make_feature(&vb, local_plane("face_b", pb));
            gizmo.m_selected_features.first.feature = fa;
            gizmo.m_selected_features.first.source = fa;
            gizmo.m_selected_features.second.feature = fb;
            gizmo.m_selected_features.second.source = fb;
            gizmo.m_hit_different_volumes = vols;
            gizmo.m_hit_order_volumes = vols;
            gizmo.m_assembly_action = Measure::get_assembly_action(fa, fb);
            std::string action = act.value("action", "parallel");
            if (action == "parallel") gizmo.set_to_parallel(same, true, false);
            else if (action == "center_coincidence") gizmo.set_to_center_coincidence(same);
            else if (action == "reverse_rotation") gizmo.set_to_reverse_rotation(same, 1);
            else if (action == "around_center") gizmo.set_to_around_center_of_faces(same, static_cast<float>(act.value("value", 0.0)));
            else if (action == "parallel_distance") gizmo.set_parallel_distance(same, static_cast<float>(act.value("value", 0.0)));
            else if (action == "set_xyz") {
                // GLGizmoMeasure::show_distance_xyz_ui source expression (:2250-2263, :1999-2009).
                const Measure::MeasurementResult &m = Measure::get_measurement(fa, fb, true);
                Vec3d distance = Vec3d::Zero();
                if (m.distance_xyz.has_value() && m.distance_xyz->norm() > 1e-4)
                    distance = *m.distance_xyz;
                else if (m.distance_infinite.has_value())
                    distance = m.distance_infinite->to - m.distance_infinite->from;
                else if (m.distance_strict.has_value())
                    distance = m.distance_strict->to - m.distance_strict->from;
                if (act.value("use_inches", false)) distance = 0.0393700787 * distance;
                int axis = act.value("axis", 0);
                double shown = act.value("value", 0.0);
                Vec3d displacement = Vec3d::Zero();
                if (std::abs(shown - distance[axis]) > 1e-4) displacement[axis] = shown - distance[axis];
                if (displacement.norm() > 0.0f) gizmo.set_distance(same, displacement);
            }
            auto matrix_json = [](const Transform3d &m) {
                Json out = Json::array();
                for (int r = 0; r < 4; ++r)
                    for (int c = 0; c < 4; ++c)
                        out.push_back(double_hex(m(r, c)));
                return out;
            };
            Json warnings = Json::array();
            if (act.value("single_mesh", false))
                warnings.push_back("Warning: please select two different meshes.");
            if (act.value("wrong_feature", false)) {
                if (act.value("mode", "face") == "point")
                    warnings.push_back("Warning: please select Point's or Circle's feature.");
                else
                    warnings.push_back("Warning: please select Plane's feature.");
            }
            if (!same && !act.value("single_mesh", false))
                warnings.push_back("Warning: It is recommended to assemble objects first,\nbecause they are restricted to the bed\nand only parts can be lifted.");
            actions_out.push_back(Json{
                {"action", action},
                {"a_inst", matrix_json(va.inst.get_matrix())},
                {"a_vol", matrix_json(va.vol.get_matrix())},
                {"b_inst", matrix_json(vb.inst.get_matrix())},
                {"b_vol", matrix_json(vb.vol.get_matrix())},
                {"warnings", warnings},
                {"snapshots", GUI::plater().snapshots},
            });
        }
    }
    if (spec.contains("actions")) out["actions"] = actions_out;
    return out;
}

int main(int argc, char **argv)
{
    if (argc != 2) {
        std::cerr << "usage: measure-probe FIXTURE.json\n";
        return 2;
    }
    std::ifstream stream(argv[1]);
    if (!stream) {
        std::cerr << "cannot open " << argv[1] << "\n";
        return 1;
    }
    Json spec;
    stream >> spec;
    Json out = run_fixture(spec);
    std::cout << out.dump(2) << "\n";
    return 0;
}
