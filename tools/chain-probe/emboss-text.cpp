// Runtime observer for Slic3r::Emboss text shapes and orthographic meshes in libslic3r v2.5.5.
#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"
#define NANOSVGRAST_IMPLEMENTATION
#include "nanosvg/nanosvgrast.h"
#include "libslic3r/Emboss.hpp"
#include "libslic3r/NSVGUtils.hpp"
#include "libslic3r/format.hpp"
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


namespace {

// Copied from GLGizmoSVG.cpp:1058-1205 (anonymous namespace there): the warning
// text is compared against the Rust port in emboss_svg.rs.
void add_comma_separated(std::string &result, const std::string &add) {
    if (!result.empty()) result += ", ";
    result += add;
}

const float warning_precision = 1e-4f;

std::string create_fill_warning(const NSVGshape &shape) {
    if (!(shape.flags & NSVG_FLAGS_VISIBLE) || shape.fill.type == NSVG_PAINT_NONE) return {};
    std::string warning;
    if ((shape.opacity - 1.f + warning_precision) <= 0.f)
        add_comma_separated(warning, Slic3r::format("Opacity (%1%)", shape.opacity));
    bool is_fill_gradient = shape.fillGradient[0] != '\0';
    if (is_fill_gradient)
        add_comma_separated(warning, Slic3r::format("Color gradient (%1%)", shape.fillGradient));
    switch (shape.fill.type) {
    case NSVG_PAINT_UNDEF: add_comma_separated(warning, "Undefined fill type"); break;
    case NSVG_PAINT_LINEAR_GRADIENT:
        if (!is_fill_gradient) add_comma_separated(warning, "Linear gradient");
        break;
    case NSVG_PAINT_RADIAL_GRADIENT:
        if (!is_fill_gradient) add_comma_separated(warning, "Radial gradient");
        break;
    default: break;
    }
    bool is_closed = false;
    for (NSVGpath *path = shape.paths; path != NULL; path = path->next)
        if (path->next == NULL && path->closed) is_closed = true;
    if (shape.fill.type != NSVG_PAINT_NONE && !is_closed)
        add_comma_separated(warning, "Open filled path");
    return warning;
}

std::string create_stroke_warning(const NSVGshape &shape) {
    std::string warning;
    if (!(shape.flags & NSVG_FLAGS_VISIBLE) || shape.stroke.type == NSVG_PAINT_NONE || shape.strokeWidth <= 1e-5f)
        return {};
    if ((shape.opacity - 1.f + warning_precision) <= 0.f)
        add_comma_separated(warning, Slic3r::format("Opacity (%1%)", shape.opacity));
    bool is_stroke_gradient = shape.strokeGradient[0] != '\0';
    if (is_stroke_gradient)
        add_comma_separated(warning, Slic3r::format("Color gradient (%1%)", shape.strokeGradient));
    switch (shape.stroke.type) {
    case NSVG_PAINT_UNDEF: add_comma_separated(warning, "Undefined stroke type"); break;
    case NSVG_PAINT_LINEAR_GRADIENT:
        if (!is_stroke_gradient) add_comma_separated(warning, "Linear gradient");
        break;
    case NSVG_PAINT_RADIAL_GRADIENT:
        if (!is_stroke_gradient) add_comma_separated(warning, "Radial gradient");
        break;
    default: break;
    }
    return warning;
}

std::vector<std::string> create_shape_warnings(const NSVGimage &image, const EmbossShape &shape, float scale) {
    std::vector<std::string> result;
    auto add_warning = [&result, &image](size_t index, const std::string &message) {
        if (result.empty()) result = std::vector<std::string>(Slic3r::get_shapes_count(image) * 2);
        std::string &res = result[index];
        if (res.empty()) res = message;
        else res += '\n' + message;
    };
    if (!shape.final_shape.is_healed) {
        for (const ExPolygonsWithId &i : shape.shapes_with_ids)
            if (!i.is_healed)
                add_warning(i.id, "Path can't be healed from self-intersection and multiple points.");
        add_warning(0, "Final shape contains self-intersection or multiple points with same coordinate.");
    }
    size_t shape_index = 0;
    for (NSVGshape *shape_ptr = image.shapes; shape_ptr != NULL; shape_ptr = shape_ptr->next, ++shape_index) {
        const NSVGshape &s = *shape_ptr;
        if (!(s.flags & NSVG_FLAGS_VISIBLE)) {
            add_warning(shape_index * 2, Slic3r::format("Shape is marked as invisible (%1%).", s.id));
            continue;
        }
        std::string fill_warning = create_fill_warning(s);
        if (!fill_warning.empty())
            add_warning(shape_index * 2, Slic3r::format("Fill of shape (%1%) contains unsupported: %2%.", s.id, fill_warning));
        float minimal_width_in_mm = 1e-3f;
        if (s.strokeWidth <= minimal_width_in_mm * scale) {
            add_warning(shape_index * 2, Slic3r::format("Stroke of shape (%1%) is too thin (minimal width is %2% mm).", s.id, minimal_width_in_mm));
            continue;
        }
        std::string stroke_warning = create_stroke_warning(s);
        if (!stroke_warning.empty())
            add_warning(shape_index * 2 + 1, Slic3r::format("Stroke of shape (%1%) contains unsupported: %2%.", s.id, stroke_warning));
    }
    return result;
}

} // namespace

int main() {
    std::string line;
    while (std::getline(std::cin, line)) {
        if (line.empty()) continue;
        try {
            const Json request = Json::parse(line);
            if (request.contains("svg")) {
                const std::string data = request.at("svg").get<std::string>();
                const double scale = request.value("scale", 1.0);
                const double tolerance_mm = 0.1;
                const double tolerance = (tolerance_mm * tolerance_mm) / SCALING_FACTOR / SCALING_FACTOR / scale / scale;
                NSVGLineParams params{tolerance};
                NSVGimage_ptr image = Slic3r::nsvgParse(data, "mm", 96.0f);
                if (!image) {
                    std::cout << Json{{"error", "nsvgParse returned null"}}.dump() << std::endl;
                    continue;
                }
                ExPolygonsWithIds shapes = Slic3r::create_shape_with_ids(*image, params);
                EmbossShape emboss;
                emboss.shapes_with_ids = shapes;
                ExPolygons final_shape = Slic3r::union_with_delta(emboss, Emboss::UNION_DELTA, Emboss::UNION_MAX_ITERATIN);
                std::vector<std::string> warnings = create_shape_warnings(*image, emboss, static_cast<float>(scale));
                Json response{
                    {"shapes", shapes_json(shapes)},
                    {"final_is_healed", emboss.final_shape.is_healed},
                    {"final", expolygons_json(final_shape)},
                    {"warnings", warnings},
                    {"image_size", Json::array({image->width, image->height})},
                    {"shape_count", Slic3r::get_shapes_count(*image)},
                };
                std::cout << response.dump() << std::endl;
                continue;
            }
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
