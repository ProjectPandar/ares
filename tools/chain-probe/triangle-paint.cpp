// Runtime observer for TriangleSelector brush/fill painting in libslic3r v2.5.5.
// Reads one JSON request per line and writes the per-action paint strings (`get_triangle_as_string`) as JSON.
#include "libslic3r/TriangleSelector.hpp"
#include "libslic3r/TriangleMesh.hpp"
#include "libslic3r/Geometry.hpp"
#include <nlohmann/json.hpp>
#include <cmath>
#include <iostream>
#include <string>

using namespace Slic3r;
using Json = nlohmann::json;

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

static Json paint_strings(const TriangleSelector &selector, size_t triangles) {
    const TriangleSelector::TriangleSplittingData data = selector.serialize();
    Json result = Json::object();
    for (size_t index = 0; index < data.triangles_to_split.size(); ++index) {
        const auto &entry = data.triangles_to_split[index];
        const int start = entry.bitstream_start_idx;
        const int end = index + 1 == data.triangles_to_split.size()
            ? int(data.bitstream.size())
            : data.triangles_to_split[index + 1].bitstream_start_idx;
        std::string out;
        for (int offset = start; offset < end; offset += 4) {
            int next_code = 0;
            for (int bit = 3; bit >= 0; --bit) {
                next_code = next_code << 1;
                next_code |= int(data.bitstream[offset + bit]);
            }
            char digit = next_code < 10 ? char(next_code + '0') : char(next_code - 10 + 'A');
            out.insert(out.begin(), digit);
        }
        result[std::to_string(entry.triangle_idx)] = out;
    }
    (void)triangles;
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
            TriangleSelector selector(mesh, 0.6f);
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
                    } else if (tool == "smartFill") {
                        const float angle = action.at("smart_fill_angle").get<float>();
                        selector.seed_fill_select_triangles(hit, facet, trafo_no_translate, clipping, angle, highlight, up, true);
                        selector.seed_fill_apply_on_triangles(state);
                        selector.seed_fill_unselect_all_triangles();
                    } else {
                        throw std::runtime_error("unknown tool: " + tool);
                    }
                }
                states.push_back(paint_strings(selector, triangle_count));
            }
            std::cout << Json{{"states", states}}.dump() << std::endl;
        } catch (const std::exception &error) {
            std::cout << Json{{"error", error.what()}}.dump() << std::endl;
        }
    }
    return 0;
}
