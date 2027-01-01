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
#include "libslic3r/TriangleMeshSlicer.hpp"
#include "libslic3r/AABBTreeLines.hpp"
#include "libslic3r/ExPolygonsIndex.hpp"
#include "libslic3r/ClipperUtils.hpp"
#include "libslic3r/Polygon.hpp"
#include "libslic3r/Line.hpp"
#include <nlohmann/json.hpp>
#include <boost/nowide/convert.hpp>
#include <cmath>
#include <iostream>
#include <string>
#include <vector>

using namespace Slic3r;
using namespace Slic3r::Emboss;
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


namespace {

Transform3d parse_transform(const Json &values) {
    Transform3d result = Transform3d::Identity();
    for (int column = 0; column < 4; ++column)
        for (int row = 0; row < 4; ++row)
            result.matrix()(row, column) = values.at(column * 4 + row).get<double>();
    return result;
}

struct ProbePart {
    indexed_triangle_set its;
    Transform3d transform;
};

TextLines select_closest_contour(const std::vector<Polygons> &line_contours) {
    TextLines result;
    result.reserve(line_contours.size());
    Vec2d zero(0., 0.);
    for (const Polygons &polygons : line_contours) {
        if (polygons.empty()) {
            result.emplace_back();
            continue;
        }
        ExPolygons expolygons = union_ex(polygons);
        std::vector<Linef> linesf = to_linesf(expolygons);
        AABBTreeIndirect::Tree2d tree = AABBTreeLines::build_aabb_tree_over_indexed_lines(linesf);
        size_t line_idx = 0;
        Vec2d hit_point;
        AABBTreeLines::squared_distance_to_indexed_lines(linesf, tree, zero, line_idx, hit_point);
        ExPolygonsIndices cvt(expolygons);
        ExPolygonsIndex index = cvt.cvt(static_cast<uint32_t>(line_idx));
        const Polygon &polygon = index.is_contour() ? expolygons[index.expolygons_index].contour
                                                    : expolygons[index.expolygons_index].holes[index.hole_index()];
        Point hit_point_int = hit_point.cast<Point::coord_type>();
        result.emplace_back(TextLine{polygon, PolygonPoint{index.point_index, hit_point_int}});
    }
    return result;
}

std::vector<BoundingBoxes> create_line_bounds(const ExPolygonsWithIds &shapes, size_t count_lines) {
    std::vector<BoundingBoxes> result(count_lines);
    size_t text_line_index = 0;
    for (const ExPolygonsWithId &shape_id : shapes) {
        BoundingBox bb;
        if (!shape_id.expoly.empty()) bb = get_extents(shape_id.expoly);
        result[text_line_index].push_back(bb);
        if (shape_id.id == Emboss::ENTER_UNICODE) ++text_line_index;
    }
    return result;
}

Json text_lines_json(const TextLines &lines, const PolygonPoints &samples, const std::vector<double> &angles) {
    Json result = Json::array();
    for (size_t index = 0; index < lines.size(); ++index) {
        const TextLine &line = lines[index];
        Json polygon = Json::array();
        for (const Point &point : line.polygon.points) polygon.push_back(point_json(point));
        Json sample = samples.empty() ? Json(nullptr)
            : Json{{"point", point_json(samples[index].point)}, {"index", samples[index].index}};
        Json angle = angles.empty() ? Json(nullptr) : Json(angles[index]);
        result.push_back(Json{{"polygon", polygon}, {"start_index", line.start.index},
                              {"start_point", point_json(line.start.point)}, {"y", line.y},
                              {"sample", sample}, {"angle", angle}});
    }
    return result;
}

Json per_glyph_request(const Json &request) {
    const std::string text = request.at("text").get<std::string>();
    const std::string font_path = request.at("font").get<std::string>();
    FontProp prop(request.at("height").get<float>());
    prop.per_glyph = true;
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

    auto font = Emboss::create_font_file(font_path.c_str());
    if (!font) throw std::runtime_error("cannot load font");
    Emboss::FontFileWithCache font_with_cache(std::move(font));
    const Emboss::FontFile &ff = *font_with_cache.font_file;
    const std::wstring wide = boost::nowide::widen(text);
    ExPolygonsWithIds shapes = Emboss::text2vshapes(font_with_cache, wide, prop, []() { return false; });
    const double scale = Emboss::get_text_shape_scale(prop, ff);
    const double depth = request.at("depth").get<double>();
    const bool is_outside = request.value("is_outside", true);
    std::optional<float> from_surface;
    if (request.contains("from_surface") && !request["from_surface"].is_null())
        from_surface = request["from_surface"].get<float>();
    const Transform3d text_tr = parse_transform(request.at("text_transform"));

    std::vector<ProbePart> parts;
    for (const Json &part : request.at("parts")) {
        ProbePart probe;
        for (const Json &v : part.at("vertices")) {
            const auto &a = v;
            probe.its.vertices.emplace_back(static_cast<float>(a[0].get<double>()),
                                            static_cast<float>(a[1].get<double>()),
                                            static_cast<float>(a[2].get<double>()));
        }
        for (const Json &t : part.at("triangles")) {
            const auto &a = t;
            probe.its.indices.emplace_back(static_cast<int>(a[0].get<int>()),
                                           static_cast<int>(a[1].get<int>()),
                                           static_cast<int>(a[2].get<int>()));
        }
        probe.transform = parse_transform(part.at("transform"));
        parts.push_back(std::move(probe));
    }

    const unsigned count_lines = Emboss::get_count_lines(wide);
    const double line_height_mm = Emboss::get_line_height(ff, prop) * scale;
    const double line_offset = prop.size_in_mm * (1.0 / 3.0);
    const double first_line_center = line_offset + Emboss::get_align_y_offset_in_mm(prop.align.second, count_lines, ff, prop);
    std::vector<float> line_centers(count_lines);
    for (unsigned i = 0; i < count_lines; ++i)
        line_centers[i] = static_cast<float>(first_line_center - i * line_height_mm);

    const Transform3d rotation = Transform3d(Eigen::AngleAxisd(-M_PI_2, Vec3d::UnitX()));
    const Transform3d c_trafo = text_tr * rotation;
    const Transform3d c_trafo_inv = c_trafo.inverse();
    std::vector<Polygons> line_contours(count_lines);
    for (const ProbePart &part : parts) {
        MeshSlicingParams slicing_params;
        slicing_params.trafo = c_trafo_inv * part.transform;
        for (unsigned i = 0; i < count_lines; ++i) {
            const Polygons polys = Slic3r::slice_mesh(part.its, line_centers[i], slicing_params);
            if (polys.empty()) continue;
            line_contours[i].insert(line_contours[i].end(), polys.begin(), polys.end());
        }
    }
    for (Polygons &contours : line_contours) {
        if (!contours.empty()) continue;
        for (const ProbePart &part : parts) {
            MeshSlicingParams slicing_params;
            slicing_params.trafo = c_trafo_inv * part.transform;
            const Polygons polys = Slic3r::slice_mesh(part.its, 0.f, slicing_params);
            if (polys.empty()) continue;
            contours.insert(contours.end(), polys.begin(), polys.end());
        }
    }
    TextLines lines = select_closest_contour(line_contours);
    for (unsigned i = 0; i < count_lines; ++i) lines[i].y = line_centers[i];

    std::vector<BoundingBoxes> bbs = create_line_bounds(shapes, count_lines);
    const int32_t em_2_polygon = static_cast<int32_t>(std::round(scale_(5.0)));
    const double depth_lattice = depth / scale;
    const auto scale_tr = Eigen::Scaling(scale);
    indexed_triangle_set mesh;
    Json lines_json = Json::array();
    size_t s_i_offset = 0;
    for (unsigned line_index = 0; line_index < lines.size(); ++line_index) {
        const BoundingBoxes &line_bbs = bbs[line_index];
        const TextLine &line = lines[line_index];
        PolygonPoints samples = Emboss::sample_slice(line, line_bbs, scale);
        std::vector<double> angles = Emboss::calculate_angles(em_2_polygon, samples, line.polygon);
        lines_json.push_back(text_lines_json(TextLines{line}, samples, angles)[0]);
        for (size_t i = 0; i < line_bbs.size(); ++i) {
            const BoundingBox &letter_bb = line_bbs[i];
            if (!letter_bb.defined) continue;
            const Vec2d to_zero_vec = letter_bb.center().cast<double>() * scale;
            float surface_offset = is_outside ? -0.015f : (static_cast<float>(-depth) + 0.015f);
            if (from_surface.has_value()) surface_offset += *from_surface;
            Eigen::Translation<double, 3> to_zero(-to_zero_vec.x(), 0., static_cast<double>(surface_offset));
            const double angle = angles[i];
            Eigen::AngleAxisd rotate(angle + M_PI_2, Vec3d::UnitY());
            const PolygonPoint &sample = samples[i];
            Vec2d offset_vec = unscale(sample.point);
            Eigen::Translation<double, 3> offset_tr(offset_vec.x(), 0., -offset_vec.y());
            Transform3d tr = offset_tr * rotate * to_zero * scale_tr;
            const ExPolygons &letter_shape = shapes[s_i_offset + i].expoly;
            auto project_z = std::make_unique<Emboss::ProjectZ>(depth_lattice);
            Emboss::ProjectTransform project(std::move(project_z), tr);
            indexed_triangle_set glyph_its = Emboss::polygons2model(letter_shape, project);
            its_merge(mesh, std::move(glyph_its));
        }
        s_i_offset += line_bbs.size();
    }
    return Json{{"mesh", mesh_json(mesh)}, {"lines", lines_json}, {"scale", scale}};
}

} // namespace

int main() {
    std::string line;
    while (std::getline(std::cin, line)) {
        if (line.empty()) continue;
        try {
            const Json request = Json::parse(line);
            if (request.contains("per_glyph")) {
                std::cout << per_glyph_request(request).dump() << std::endl;
                continue;
            }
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
