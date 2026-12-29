// Runtime observer for Slic3r::Emboss text shapes and orthographic meshes in libslic3r v2.5.5.
#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"
#define NANOSVGRAST_IMPLEMENTATION
#include "nanosvg/nanosvgrast.h"
#include "libslic3r/Emboss.hpp"
#include "libslic3r/EmbossShape.hpp"
#include "libslic3r/TextConfiguration.hpp"
#include "libslic3r/Geometry.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/TriangleMesh.hpp"
#include <nlohmann/json.hpp>
#include <boost/nowide/convert.hpp>
#include <cmath>
#include <iostream>
#include <string>
#include <vector>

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

}}

static Json point_json(const Point &p) { return Json::array({p.x(), p.y()}); }

static Json polygon_json(const Polygon &polygon) {
    Json result = Json::array();
    for (const Point &p : polygon.points) result.push_back(point_json(p));
    return result;
}

static Json expolygon_json(const ExPolygon &expolygon) {
    Json holes = Json::array();
    for (const Polygon &hole : expolygon.holes) holes.push_back(polygon_json(hole));
    return Json{{"contour", polygon_json(expolygon.contour)}, {"holes", holes}};
}

static Json expolygons_json(const ExPolygons &expolygons) {
    Json result = Json::array();
    for (const ExPolygon &expolygon : expolygons) result.push_back(expolygon_json(expolygon));
    return result;
}

static Json shapes_json(const ExPolygonsWithIds &shapes) {
    Json result = Json::array();
    for (const ExPolygonsWithId &shape : shapes) {
        result.push_back(Json{
            {"id", shape.id},
            {"is_healed", shape.is_healed},
            {"expolygons", expolygons_json(shape.expoly)},
        });
    }
    return result;
}

static Json mesh_json(const indexed_triangle_set &its) {
    Json vertices = Json::array();
    for (const auto &v : its.vertices) vertices.push_back(Json::array({v.x(), v.y(), v.z()}));
    Json indices = Json::array();
    for (const auto &t : its.indices) indices.push_back(Json::array({t.x(), t.y(), t.z()}));
    return Json{{"vertices", vertices}, {"indices", indices}};
}

int main() {
    std::string line;
    while (std::getline(std::cin, line)) {
        if (line.empty()) continue;
        try {
            const Json request = Json::parse(line);
            const std::string text = request.at("text").get<std::string>();
            const std::string font_path = request.at("font").get<std::string>();
            FontProp prop(request.at("height").get<float>());
            prop.per_glyph = false;
            if (request.contains("char_gap") && !request["char_gap"].is_null()) prop.char_gap = request["char_gap"].get<int>();
            if (request.contains("line_gap") && !request["line_gap"].is_null()) prop.line_gap = request["line_gap"].get<int>();
            if (request.contains("boldness") && !request["boldness"].is_null()) prop.boldness = request["boldness"].get<float>();
            if (request.contains("skew") && !request["skew"].is_null()) prop.skew = request["skew"].get<float>();
            if (request.contains("collection") && !request["collection"].is_null()) prop.collection_number = request["collection"].get<unsigned int>();
            const std::string horizontal = request.value("horizontal", "center");
            const std::string vertical = request.value("vertical", "center");
            if (horizontal == "left") prop.align.first = FontProp::HorizontalAlign::left;
            else if (horizontal == "right") prop.align.first = FontProp::HorizontalAlign::right;
            if (vertical == "top") prop.align.second = FontProp::VerticalAlign::top;
            else if (vertical == "bottom") prop.align.second = FontProp::VerticalAlign::bottom;
            EmbossStyle style{"Font", font_path, EmbossStyle::Type::file_path, prop};
            TextConfiguration tc{style, text};
            auto font = Emboss::create_font_file(font_path.c_str());
            if (!font) throw std::runtime_error("cannot load font");
            Slic3r::Emboss::FontFileWithCache font_with_cache(std::move(font));
            std::wstring wide = boost::nowide::widen(text);
            ExPolygonsWithIds shapes = Emboss::text2vshapes(font_with_cache, wide, prop, [](){ return false; });
            EmbossShape emboss;
            emboss.shapes_with_ids = shapes;
            const Slic3r::Emboss::FontFile &ff = *font_with_cache.font_file;
            emboss.scale = Emboss::get_text_shape_scale(prop, ff);
            EmbossProjection projection;
            projection.depth = request.at("depth").get<double>();
            const double depth = projection.depth / emboss.scale;
            auto project_z = std::make_unique<Emboss::ProjectZ>(depth);
            const bool is_outside = request.value("is_outside", true);
            float offset = is_outside ? -0.015f : (0.015f - static_cast<float>(projection.depth));
            if (request.contains("from_surface") && !request["from_surface"].is_null())
                offset += request["from_surface"].get<float>();
            Transform3d tr = Eigen::Translation<double, 3>(0., 0., static_cast<double>(offset)) * Eigen::Scaling(emboss.scale);
            Emboss::ProjectTransform project(std::move(project_z), tr);
            ExPolygons final_shape = Slic3r::union_with_delta(emboss, Slic3r::Emboss::UNION_DELTA, Slic3r::Emboss::UNION_MAX_ITERATIN);
            indexed_triangle_set mesh = Emboss::polygons2model(final_shape, project);
            Json response{
                {"shapes", shapes_json(shapes)},
                {"final_is_healed", emboss.final_shape.is_healed},
                {"final", expolygons_json(final_shape)},
                {"mesh", mesh_json(mesh)},
            };
            std::cout << response.dump() << std::endl;
        } catch (const std::exception &error) {
            std::cout << Json{{"error", error.what()}}.dump() << std::endl;
        }
    }
    return 0;
}
