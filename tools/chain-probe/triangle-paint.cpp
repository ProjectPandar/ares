// Runtime observer for TriangleSelector brush/fill painting in libslic3r v2.5.5.
// Reads one JSON request per line and writes the per-action paint strings (`get_triangle_as_string`) as JSON.
// nanosvg is header-only; libslic3r references it from its 3MF/SVG code without the implementation.
#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"
#define NANOSVGRAST_IMPLEMENTATION
#include "nanosvg/nanosvgrast.h"
#include "libslic3r/TriangleSelector.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/TriangleMesh.hpp"
#include "libslic3r/Geometry.hpp"
#include "libslic3r/AABBTreeIndirect.hpp"
#include <nlohmann/json.hpp>
#include <cmath>
#include <iostream>
#include <queue>
#include <set>
#include <string>

using namespace Slic3r;
using Json = nlohmann::json;

namespace Slic3r { namespace GUI {

struct PlaterStub {
    bool is_wireframe_enabled() const { return false; }
    bool is_show_wireframe() const { return false; }
};
struct AppStub {
    PlaterStub value;
    PlaterStub *plater() { return &value; }
};
inline AppStub &wxGetApp() {
    static AppStub app;
    return app;
}

struct TrianglePatch {
    std::vector<float> patch_vertices;
    std::vector<int> triangle_indices;
    std::vector<int> facet_indices;
    EnforcerBlockerType type = EnforcerBlockerType::NONE;
    std::set<EnforcerBlockerType> neighbor_types;
    float area = 0.f;
    bool is_fragment() const;
};

class TriangleSelectorPatch : public TriangleSelector {
public:
    explicit TriangleSelectorPatch(const TriangleMesh &mesh, float edge_limit = 0.6f)
        : TriangleSelector(mesh, edge_limit) {}
    void update_selector_triangles();
    void update_triangles_per_patch();
    static constexpr float GapAreaMin = 0.f;
    static constexpr float GapAreaMax = 5.f;
    static constexpr float GapAreaStep = 0.2f;
    static float gap_area;
    std::vector<TrianglePatch> m_triangle_patches;
    bool m_need_wireframe = false;
    bool m_filter_state = false;
};

#include "triangle-paint-extracted.inc"

}}


static Vec3f vec3(const Json &value) {
    return Vec3f(value[0].get<float>(), value[1].get<float>(), value[2].get<float>());
}

static Transform3d transform(const Json &rows) {
    Matrix4d matrix;
    for (int row = 0; row < 4; ++row)
        for (int column = 0; column < 4; ++column)
            matrix(row, column) = rows[row][column].get<double>();
    return Transform3d(matrix);
}

static Json paint_strings(const TriangleSelector &selector, const TriangleMesh &mesh, size_t triangles) {
    Model model;
    ModelObject *object = model.add_object();
    ModelVolume *volume = object->add_volume(mesh, false);
    volume->supported_facets.set(selector);
    Json result = Json::object();
    for (size_t index = 0; index < triangles; ++index) {
        const std::string text = volume->supported_facets.get_triangle_as_string(int(index));
        if (!text.empty())
            result[std::to_string(index)] = text;
    }
    return result;
}

int main() {
    std::string line;
    while (std::getline(std::cin, line)) {
        if (line.empty())
            continue;
        try {
            const Json request = Json::parse(line);
            indexed_triangle_set its;
            for (const auto &vertex : request.at("vertices"))
                its.vertices.emplace_back(vec3(vertex));
            for (const auto &triangle : request.at("indices"))
                its.indices.emplace_back(triangle[0].get<int>(), triangle[1].get<int>(), triangle[2].get<int>());
            const size_t triangle_count = its.indices.size();
            TriangleMesh mesh(its);
            GUI::TriangleSelectorPatch selector(mesh, 0.6f);
            const TriangleSelector::ClippingPlane clipping;
            Json states = Json::array();
            for (const auto &action : request.at("actions")) {
                const std::string tool = action.at("tool").get<std::string>();
                if (tool == "eraseAll") {
                    selector.reset();
                } else {
                    const int facet = action.at("tri").get<int>();
                    const Vec3f hit = vec3(action.at("hit"));
                    const Transform3d trafo = transform(action.at("transform"));
                    Transform3d trafo_no_translate = trafo;
                    trafo_no_translate.translation() = Vec3d::Zero();
                    const Vec3f camera = vec3(action.at("camera"));
                    const Vec3f camera_mesh = (trafo.inverse() * camera.cast<double>()).cast<float>();
                    const float radius = action.at("radius").get<float>();
                    const float highlight = action.at("highlight").get<float>();
                    const Vec3f up = vec3(action.at("up"));
                    const auto state = static_cast<EnforcerBlockerType>(action.at("state").get<int>());
                    if (tool == "circle" || tool == "sphere") {
                        const auto type = tool == "sphere" ? TriangleSelector::CursorType::SPHERE : TriangleSelector::CursorType::CIRCLE;
                        if (action.contains("previous") && !action.at("previous").is_null()) {
                            const auto &previous = action.at("previous");
                            const Vec3f first = vec3(previous.at("hit"));
                            std::unique_ptr<TriangleSelector::Cursor> cursor =
                                TriangleSelector::DoublePointCursor::cursor_factory(first, hit, camera_mesh, radius, type, trafo, clipping);
                            selector.select_patch(previous.at("tri").get<int>(), std::move(cursor), state, trafo_no_translate, true, highlight, up);
                        } else {
                            std::unique_ptr<TriangleSelector::Cursor> cursor =
                                TriangleSelector::SinglePointCursor::cursor_factory(hit, camera_mesh, radius, type, trafo, clipping);
                            selector.select_patch(facet, std::move(cursor), state, trafo_no_translate, true, highlight, up);
                        }
                    } else if (tool == "heightRange") {
                        const float height = action.at("height").get<float>();
                        const Vec3d hit_world = trafo * hit.cast<double>();
                        const float z_world = static_cast<float>(hit_world.z());
                        std::unique_ptr<TriangleSelector::Cursor> cursor =
                            TriangleSelector::SinglePointCursor::cursor_factory(z_world, camera_mesh, height, trafo, clipping);
                        selector.select_patch(facet, std::move(cursor), state, trafo_no_translate, true, highlight, up);
                    } else if (tool == "gapFill") {
                        GUI::TriangleSelectorPatch::gap_area = action.at("gap_area").get<float>();
                        selector.m_triangle_patches.clear();
                        selector.update_triangles_per_patch();
                        selector.update_selector_triangles();
                    } else if (tool == "smartFill") {
                        const float angle = action.at("smart_fill_angle").get<float>();
                        selector.seed_fill_select_triangles(hit, facet, trafo_no_translate, clipping, angle, highlight, up, true);
                        selector.seed_fill_apply_on_triangles(state);
                        selector.seed_fill_unselect_all_triangles();
                    } else if (tool == "triangle") {
                        selector.bucket_fill_select_triangles(hit, facet, clipping, -1.f, false, true);
                        selector.seed_fill_apply_on_triangles(state);
                        selector.seed_fill_unselect_all_triangles();
                    } else if (tool == "fill") {
                        const float angle = action.at("smart_fill_angle").get<float>();
                        selector.bucket_fill_select_triangles(hit, facet, clipping, angle, true, true);
                        selector.seed_fill_apply_on_triangles(state);
                        selector.seed_fill_unselect_all_triangles();
                    } else {
                        throw std::runtime_error("unknown tool: " + tool);
                    }
                }
                states.push_back(paint_strings(selector, mesh, triangle_count));
            }
            Json response{{"states", states}};
            if (request.contains("closest")) {
                Json closest_result = Json::array();
                const auto tree = AABBTreeIndirect::build_aabb_tree_over_indexed_triangle_set(its.vertices, its.indices);
                for (const auto &query : request.at("closest")) {
                    const Vec3f query_f = vec3(query);
                    const Vec3d query_d = query_f.cast<double>();
                    size_t facet_idx = 0;
                    Vec3d closest_point = Vec3d::Zero();
                    AABBTreeIndirect::squared_distance_to_indexed_triangle_set(
                        its.vertices, its.indices, tree, query_d, facet_idx, closest_point);
                    closest_result.push_back(int(facet_idx));
                }
                response["closest"] = closest_result;
            }
            std::cout << response.dump() << std::endl;
        } catch (const std::exception &error) {
            std::cout << Json{{"error", error.what()}}.dump() << std::endl;
        }
    }
    return 0;
}
