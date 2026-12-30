#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"
#include "brim-ears-source-pin.hpp"
#include "libslic3r/libslic3r.h"
#include "libslic3r/BrimEarsPoint.hpp"
#include "libslic3r/ClipperUtils.hpp"
#include "libslic3r/ExPolygon.hpp"
#include "libslic3r/Geometry.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/MultiPoint.hpp"
#include "libslic3r/Point.hpp"
#include "libslic3r/Polygon.hpp"
#include "libslic3r/TriangleMesh.hpp"
#include "libslic3r/TriangleMeshSlicer.hpp"
#include <nlohmann/json.hpp>
#include <tbb/global_control.h>
#include <algorithm>
#include <cmath>
#include <cstdint>
#include <fstream>
#include <iostream>
#include <map>
#include <memory>
#include <sstream>
#include <stdexcept>
#include <string>
#include <vector>

using namespace Slic3r;
using Json = nlohmann::json;

namespace Slic3r { namespace GUI {

struct GLVolume {
    Geometry::Transformation instance_transformation;
    Geometry::Transformation volume_transformation;
    unsigned int model_volume_index = 0;

    const Geometry::Transformation &get_instance_transformation() const { return instance_transformation; }
    const Geometry::Transformation &get_volume_transformation() const { return volume_transformation; }
};

struct Selection {
    using IndicesList = std::vector<unsigned int>;
    std::vector<GLVolume> volumes;
    IndicesList indices;

    const IndicesList &get_volume_idxs() const { return indices; }
    const GLVolume *get_volume(unsigned int idx) const {
        if (idx >= volumes.size())
            return nullptr;
        return &volumes[idx];
    }
};

struct Plater {
    struct TakeSnapshot {
        TakeSnapshot(Plater &, const char *) { ++snapshots; }
    };
    static inline int snapshots = 0;
};

struct ProbeApp {
    Model *current_model = nullptr;
    Plater plater_instance;
    Model &model() { return *current_model; }
    Plater &plater() { return plater_instance; }
};

static ProbeApp &wxGetApp()
{
    static ProbeApp app;
    return app;
}

static ModelVolume *get_model_volume(const GLVolume &volume, Model &model)
{
    if (model.objects.empty())
        return nullptr;
    ModelObject *object = model.objects.front();
    if (volume.model_volume_index >= object->volumes.size())
        return nullptr;
    return object->volumes[volume.model_volume_index];
}

class GLGizmoBrimEars {
public:
    struct CacheEntry {
        CacheEntry() : brim_point(), selected(false), is_hover(false), is_error(false), normal(0.f, 0.f, 1.f) {}
        CacheEntry(const BrimPoint &point, bool sel = false, const Vec3f &norm = Vec3f(0.f, 0.f, 1.f),
                   bool hover = false, bool error = false)
            : brim_point(point), selected(sel), is_hover(hover), is_error(error), normal(norm)
        {}

        BrimPoint brim_point;
        bool selected;
        bool is_hover;
        bool is_error;
        Vec3f normal;
    };

    struct ParentStub {
        Selection *selection = nullptr;
        Selection &get_selection() const { return *selection; }
    };

    ParentStub m_parent;
    float m_new_point_head_radius = 3.36f;
    float m_max_angle = 125.f;
    float m_detection_radius = 1.f;
    double m_detection_radius_max = 0.0;
    std::vector<CacheEntry> m_editing_cache;
    std::map<int, CacheEntry> m_single_brim;
    ExPolygons m_first_layer;
    const Vec3d m_world_normal = {0, 0, 1};

    Points generate_points(Polygon &obj_polygon, float ear_detection_length, float brim_ears_max_angle, bool is_outer);
    void first_layer_slicer();
    void get_detection_radius_max();
    ExPolygon make_polygon(BrimPoint point, const Geometry::Transformation &trsf);
    void find_single();
    bool add_point_to_cache(Vec3f pos, float head_radius, bool selected, Vec3f normal);
    void auto_generate();
    void update_model_object() {}
    void update_raycasters() {}

    // Probe harness helpers; these only prepare or read the fields the extracted methods use.
    void set_selection(Selection *selection) { m_parent.selection = selection; }
    void set_cache(const std::vector<BrimPoint> &points) {
        m_editing_cache.clear();
        for (const BrimPoint &point : points)
            m_editing_cache.emplace_back(point, false, Vec3f(0.f, 0.f, 1.f));
    }
    std::vector<bool> errors() const {
        std::vector<bool> result;
        for (const CacheEntry &entry : m_editing_cache)
            result.push_back(entry.is_error);
        return result;
    }
};

#include "brim-ears-extracted.inc"

}} // namespace Slic3r::GUI

using namespace Slic3r;
using namespace Slic3r::GUI;

static Transform3d parse_transform(const Json &values)
{
    if (!values.is_array() || values.size() != 4)
        throw std::runtime_error("transform must be a 4x4 array");
    Transform3d transform = Transform3d::Identity();
    for (int row = 0; row < 4; ++row) {
        if (!values[row].is_array() || values[row].size() != 4)
            throw std::runtime_error("transform must be a 4x4 array");
        for (int column = 0; column < 4; ++column)
            transform.matrix()(row, column) = values[row][column].get<double>();
    }
    return transform;
}

static Json points_json(const Points &points)
{
    Json result = Json::array();
    for (const Point &point : points)
        result.push_back({point.x(), point.y()});
    return result;
}

static Json polygon_json(const Polygon &polygon)
{
    return points_json(polygon.points);
}

static Json expolygons_json(const ExPolygons &polygons)
{
    Json result = Json::array();
    for (const ExPolygon &polygon : polygons) {
        Json holes = Json::array();
        for (const Polygon &hole : polygon.holes)
            holes.push_back(polygon_json(hole));
        result.push_back({{"contour", polygon_json(polygon.contour)}, {"holes", holes}});
    }
    return result;
}

static void read_mesh(const Json &volume_json, TriangleMesh &mesh, std::vector<Vec3f> &vertices,
                      std::vector<Vec3i32> &indices)
{
    for (const Json &vertex : volume_json.at("vertices")) {
        if (!vertex.is_array() || vertex.size() != 3)
            throw std::runtime_error("vertex must have three components");
        vertices.emplace_back(vertex[0].get<float>(), vertex[1].get<float>(), vertex[2].get<float>());
    }
    for (const Json &triangle : volume_json.at("indices")) {
        if (!triangle.is_array() || triangle.size() != 3)
            throw std::runtime_error("triangle must have three indices");
        indices.emplace_back(triangle[0].get<int>(), triangle[1].get<int>(), triangle[2].get<int>());
    }
    mesh = TriangleMesh(vertices, indices);
}

static ModelVolumeType parse_volume_type(const std::string &kind)
{
    if (kind == "part")
        return ModelVolumeType::MODEL_PART;
    if (kind == "negative")
        return ModelVolumeType::NEGATIVE_VOLUME;
    if (kind == "modifier")
        return ModelVolumeType::PARAMETER_MODIFIER;
    if (kind == "support_blocker")
        return ModelVolumeType::SUPPORT_BLOCKER;
    if (kind == "support_enforcer")
        return ModelVolumeType::SUPPORT_ENFORCER;
    throw std::runtime_error("unknown volume kind: " + kind);
}

static Json run_scene(const Json &scene)
{
    const Transform3d instance_transform = parse_transform(scene.at("instance_transform"));
    Model model;
    wxGetApp().current_model = &model;
    ModelObject *object = model.add_object();
    Selection selection;
    for (const Json &volume_json : scene.at("volumes")) {
        std::vector<Vec3f> vertices;
        std::vector<Vec3i32> indices;
        TriangleMesh mesh;
        read_mesh(volume_json, mesh, vertices, indices);
        const ModelVolumeType type = parse_volume_type(volume_json.at("kind").get<std::string>());
        ModelVolume *model_volume = object->add_volume(std::move(mesh), type, false);
        const unsigned int volume_index = static_cast<unsigned int>(object->volumes.size() - 1);
        (void) model_volume;
        GLVolume gl_volume;
        gl_volume.instance_transformation = Geometry::Transformation(instance_transform);
        gl_volume.volume_transformation = Geometry::Transformation(parse_transform(volume_json.at("volume_transform")));
        gl_volume.model_volume_index = volume_index;
        selection.volumes.push_back(gl_volume);
        selection.indices.push_back(static_cast<unsigned int>(selection.volumes.size() - 1));
    }

    GLGizmoBrimEars gizmo;
    gizmo.set_selection(&selection);
    gizmo.first_layer_slicer();

    Json result;
    result["first_layer"] = expolygons_json(gizmo.m_first_layer);
    result["detection_radius_max"] = gizmo.m_detection_radius_max;

    std::vector<BrimPoint> points;
    for (const Json &point_json : scene.at("points")) {
        const Json &position = point_json.at("position");
        points.emplace_back(position[0].get<float>(), position[1].get<float>(), position[2].get<float>(),
                            point_json.at("radius").get<float>());
    }
    Json polygons = Json::array();
    const Geometry::Transformation transformation(instance_transform);
    for (const BrimPoint &point : points)
        polygons.push_back({{"contour", polygon_json(gizmo.make_polygon(point, transformation).contour)},
                            {"holes", Json::array()}});
    result["make_polygons"] = polygons;

    gizmo.set_cache(points);
    gizmo.find_single();
    result["errors"] = gizmo.errors();

    Json generated = Json::array();
    for (const Json &request : scene.value("generate_requests", Json::array())) {
        Polygon polygon;
        for (const Json &point : request.at("polygon"))
            polygon.points.emplace_back(point[0].get<coord_t>(), point[1].get<coord_t>());
        Points ears = gizmo.generate_points(polygon, request.at("detection_radius").get<float>(),
                                            request.at("max_angle").get<float>(), request.at("is_outer").get<bool>());
        generated.push_back({{"polygon", polygon_json(polygon)}, {"ears", points_json(ears)}});
    }
    result["generate"] = generated;
    if (scene.contains("auto_generate")) {
        const Json &config = scene.at("auto_generate");
        gizmo.m_new_point_head_radius = config.at("new_point_head_radius").get<float>();
        gizmo.m_max_angle = config.at("max_angle").get<float>();
        gizmo.m_detection_radius = config.at("detection_radius").get<float>();
        Plater::snapshots = 0;
        gizmo.auto_generate();
        Json entries = Json::array();
        for (const GLGizmoBrimEars::CacheEntry &entry : gizmo.m_editing_cache) {
            entries.push_back({{"position", {entry.brim_point.pos.x(), entry.brim_point.pos.y(), entry.brim_point.pos.z()}},
                               {"radius", entry.brim_point.head_front_radius},
                               {"normal", {entry.normal.x(), entry.normal.y(), entry.normal.z()}},
                               {"selected", entry.selected}});
        }
        result["auto_generate"] = {{"entries", entries},
                                   {"errors", gizmo.errors()},
                                   {"snapshots", Plater::snapshots}};
        if (config.value("repeat", false)) {
            gizmo.auto_generate();
            Json repeated = Json::array();
            for (const GLGizmoBrimEars::CacheEntry &entry : gizmo.m_editing_cache) {
                repeated.push_back(
                    {{"position", {entry.brim_point.pos.x(), entry.brim_point.pos.y(), entry.brim_point.pos.z()}},
                     {"radius", entry.brim_point.head_front_radius},
                     {"normal", {entry.normal.x(), entry.normal.y(), entry.normal.z()}},
                     {"selected", entry.selected}});
            }
            result["auto_generate_repeat"] = {{"entries", repeated},
                                              {"errors", gizmo.errors()},
                                              {"snapshots", Plater::snapshots}};
        }
    }
    return result;
}

int main(int argc, char **argv)
{
    if (argc != 3) {
        std::cerr << "usage: brim-ears-probe input.json output.json\n";
        return 2;
    }
    try {
        const tbb::global_control lanes(tbb::global_control::max_allowed_parallelism, 4);
        std::ifstream input(argv[1]);
        if (!input)
            throw std::runtime_error(std::string("cannot open ") + argv[1]);
        Json request;
        input >> request;
        Json result = {{"source_pin", ORCA_SOURCE_PIN},
                       {"scenes", Json::array()}};
        for (const Json &scene : request.at("scenes"))
            result["scenes"].push_back(run_scene(scene));
        std::ofstream output(argv[2]);
        if (!output)
            throw std::runtime_error(std::string("cannot open ") + argv[2]);
        output << result.dump() << '\n';
        return 0;
    } catch (const std::exception &error) {
        std::cerr << "brim-ears-probe: " << error.what() << '\n';
        return 1;
    }
}
