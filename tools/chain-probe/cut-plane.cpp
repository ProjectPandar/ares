#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"
#include "libslic3r/AABBMesh.hpp"
#include "libslic3r/CutUtils.hpp"
#include "libslic3r/Exception.hpp"
#include "libslic3r/Format/bbs_3mf.hpp"
#include "libslic3r/Geometry.hpp"
#include "libslic3r/Preset.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "libslic3r/Utils.hpp"
#include "libslic3r/GCode/GCodeProcessor.hpp"
#include "libslic3r/Print.hpp"
#include <tbb/global_control.h>
#include "libslic3r/ObjectID.hpp"
#include "libslic3r/TriangleSelector.hpp"
#include <boost/uuid/detail/sha1.hpp>
#include <nlohmann/json.hpp>
#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <memory>
#include <iterator>
#include <sstream>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

using namespace Slic3r;
using Json = nlohmann::json;

#ifndef _u8L
#define _u8L(s) std::string(s)
#endif

namespace Slic3r { namespace GUI {
using Geometry::rotation_transform;
using Geometry::scale_transform;
using Geometry::translation_transform;
class GLGizmoCut3D {
public:
    enum class CutMode { cutPlanar, cutTongueAndGroove };
    enum class CutConnectorMode { Auto, Manual };
    size_t m_mode{0};
    CutConnectorMode m_connector_mode{CutConnectorMode::Manual};
    Vec3d m_cut_normal;
    Transform3d m_rotation_m{Transform3d::Identity()};
    float m_snap_space_proportion{0.3f};
    float m_snap_bulge_proportion{0.15f};
    void clear_selection() {}
    indexed_triangle_set get_connector_mesh(CutConnectorAttributes connector_attributes);
    void apply_cut_connectors(ModelObject* mo, const std::string& connector_name);
    void apply_connectors_in_model(ModelObject* mo, int &dowels_count);
};
#include "cut-keep-extracted.inc"
} }
using namespace Slic3r::GUI;

static std::string digest_hex(boost::uuids::detail::sha1 &hash)
{
    boost::uuids::detail::sha1::digest_type digest;
    hash.get_digest(digest);
    std::ostringstream out;
    out << std::hex << std::setfill('0');
    for (auto part : digest)
        out << std::setw(2) << static_cast<unsigned int>(part);
    return out.str();
}

static std::string read_bytes(const char *path)
{
    std::ifstream stream(path, std::ios::binary);
    if (!stream)
        throw std::runtime_error(std::string("cannot open ") + path);
    return {std::istreambuf_iterator<char>(stream), std::istreambuf_iterator<char>()};
}

static std::string sha1_bytes(const std::string &bytes)
{
    boost::uuids::detail::sha1 hash;
    hash.process_bytes(bytes.data(), bytes.size());
    return digest_hex(hash);
}

static std::string mesh_sha1(const indexed_triangle_set &mesh)
{
    boost::uuids::detail::sha1 hash;
    auto word = [&](uint32_t value) {
        for (int shift = 0; shift < 32; shift += 8)
            hash.process_byte(static_cast<unsigned char>(value >> shift));
    };
    for (const auto &vertex : mesh.vertices)
        for (int axis = 0; axis < 3; ++axis) {
            uint32_t bits;
            const float value = vertex[axis];
            std::memcpy(&bits, &value, sizeof(bits));
            word(bits);
        }
    for (const auto &triangle : mesh.indices)
        for (int axis = 0; axis < 3; ++axis)
            word(static_cast<uint32_t>(triangle[axis]));
    return digest_hex(hash);
}

static Json matrix_json(const Transform3d &transform)
{
    Json rows = Json::array();
    for (int row = 0; row < 4; ++row) {
        Json values = Json::array();
        for (int column = 0; column < 4; ++column)
            values.push_back(transform.matrix()(row, column));
        rows.push_back(values);
    }
    return rows;
}

static Json paint_json(const FacetsAnnotation &annotation, size_t triangle_count)
{
    Json map = Json::object();
    for (size_t triangle = 0; triangle < triangle_count; ++triangle) {
        std::string codes = annotation.get_triangle_as_string(static_cast<int>(triangle));
        if (!codes.empty())
            map[std::to_string(triangle)] = codes;
    }
    return map;
}

static Json object_json(const ModelObject &object)
{
    Json volumes = Json::array();
    for (const ModelVolume *volume : object.volumes) {
        const indexed_triangle_set &mesh = volume->mesh().its;
        const Transform3d build = object.instances.front()->get_matrix();
        const auto bounds = volume->mesh().transformed_bounding_box(build * volume->get_matrix());
        volumes.push_back({
            {"name", volume->name},
            {"volume_type", static_cast<int>(volume->type())},
            {"model_part", volume->is_model_part()},
            {"cut_connector", volume->is_cut_connector()},
            {"connector_type", static_cast<int>(volume->cut_info.connector_type)},
            {"radius_tolerance", volume->cut_info.radius_tolerance},
            {"height_tolerance", volume->cut_info.height_tolerance},
            {"open_edges", its_num_open_edges(mesh)},
            {"vertices", mesh.vertices.size()},
            {"triangles", mesh.indices.size()},
            {"mesh_sha1_f32le_indices_u32le", mesh_sha1(mesh)},
            {"paint_supports", paint_json(volume->supported_facets, mesh.indices.size())},
            {"paint_seam", paint_json(volume->seam_facets, mesh.indices.size())},
            {"paint_color", paint_json(volume->mmu_segmentation_facets, mesh.indices.size())},
            {"paint_fuzzy_skin", paint_json(volume->fuzzy_skin_facets, mesh.indices.size())},
            {"transform", matrix_json(volume->get_matrix())},
            {"bed_bounds", {{bounds.min.x(), bounds.max.x()}, {bounds.min.y(), bounds.max.y()},
                            {bounds.min.z(), bounds.max.z()}}},
        });
    }
    Json instances = Json::array();
    for (const ModelInstance *instance : object.instances)
        instances.push_back(matrix_json(instance->get_matrix()));
    return {{"name", object.name}, {"volumes", volumes}, {"instances", instances},
            {"cut_id", object.cut_id.id().id}, {"cut_checksum", object.cut_id.check_sum()},
            {"cut_connectors_count", object.cut_id.connectors_cnt()},
            {"bed_z_min", object.min_z()}, {"bed_z_max", object.max_z()}};
}

// Preview lines for each groove used by GLGizmoCut3D::has_valid_groove.
static Json groove_line_hits(const ModelObject &source, const Transform3d &plane,
                             const Cut::Groove &groove, float radius, int count, float gap)
{
    const auto &volume = *source.volumes.front();
    const Transform3d local = (source.instances.front()->get_matrix() * volume.get_matrix()).inverse() * plane;
    const AABBMesh mesh(volume.mesh());
    const float neck = 0.5f * groove.width;
    const float mouth = 0.5f * (groove.width + 2.f * (groove.depth / sin(groove.flaps_angle)) * cos(groove.flaps_angle));
    const float y = 0.5f * (1.5f * (1.5f * radius));
    const float taper = y * tan(groove.angle);
    const float z = 0.5f * groove.depth;
    const float outer = std::max(mouth + taper, neck + taper);
    Json hits = Json::array();
    for (int i = 0; i < count; ++i) {
        const float factor_start = -.5 * (count - 1);
        const float factor = factor_start + i;
        const float shift = factor * (gap + 2 * outer);
        for (float side : {-1.f, 1.f}) {
            const auto line = [&](float x0, float x1, float h) {
                const Vec3d origin = local * Vec3f(side * x0 + shift, -y, h).cast<double>();
                const Vec3d end = local * Vec3f(side * x1 + shift, y, h).cast<double>();
                const Vec3d dir = (end - origin).normalized();
                return !mesh.query_ray_hits(origin, dir).empty() || !mesh.query_ray_hits(origin, -dir).empty();
            };
            hits.push_back(line(mouth + taper, neck - taper, z));
            hits.push_back(line(neck + taper, mouth + taper, -z));
        }
    }
    return hits;
}

static void store_result(const char *path, Model &model, DynamicPrintConfig &config)
{
    PlateData plate;
    plate.plate_index = 0;
    for (int i = 0; i < int(model.objects.size()); ++i)
        plate.objects_and_instances.emplace_back(i, 0);
    StoreParams params;
    params.path = path;
    params.model = &model;
    params.plate_data_list = {&plate};
    params.config = &config;
    params.strategy = SaveStrategy::Silence | SaveStrategy::SplitModel;
    if (!store_bbs_3mf(params))
        throw std::runtime_error("store_bbs_3mf failed");
}


static void require_keys(const Json &obj, const std::vector<std::string> &required,
                         const std::vector<std::string> &optional = {})
{
    if (!obj.is_object())
        throw std::runtime_error("expected a JSON object");
    auto allowed = [&](const std::string &key) {
        return std::find(required.begin(), required.end(), key) != required.end() ||
               std::find(optional.begin(), optional.end(), key) != optional.end();
    };
    for (auto it = obj.begin(); it != obj.end(); ++it)
        if (!allowed(it.key()))
            throw std::runtime_error("unknown key: " + it.key());
    for (const auto &key : required)
        if (!obj.contains(key))
            throw std::runtime_error("missing key: " + key);
}

static Json array3(const Json &value, const char *name)
{
    if (!value.is_array() || value.size() != 3)
        throw std::runtime_error(std::string(name) + " must have 3 numbers");
    for (const auto &item : value)
        if (!item.is_number() || !std::isfinite(item.get<double>()))
            throw std::runtime_error(std::string(name) + " must have finite numbers");
    return value;
}

static CutConnectorType connector_type(const std::string &name)
{
    if (name == "plug") return CutConnectorType::Plug;
    if (name == "dowel") return CutConnectorType::Dowel;
    if (name == "snap") return CutConnectorType::Snap;
    throw std::runtime_error("unknown connector type: " + name);
}

static CutConnectorStyle connector_style(const std::string &name)
{
    if (name == "prism") return CutConnectorStyle::Prism;
    if (name == "frustum") return CutConnectorStyle::Frustum;
    throw std::runtime_error("unknown connector style: " + name);
}

static CutConnectorShape connector_shape(const std::string &name)
{
    if (name == "triangle") return CutConnectorShape::Triangle;
    if (name == "square") return CutConnectorShape::Square;
    if (name == "hexagon") return CutConnectorShape::Hexagon;
    if (name == "circle") return CutConnectorShape::Circle;
    throw std::runtime_error("unknown connector shape: " + name);
}

static double number(const Json &obj, const char *key)
{
    if (!obj.at(key).is_number() || !std::isfinite(obj.at(key).get<double>()))
        throw std::runtime_error(std::string(key) + " must be finite");
    return obj.at(key).get<double>();
}

static bool boolean(const Json &obj, const char *key)
{
    if (!obj.at(key).is_boolean())
        throw std::runtime_error(std::string(key) + " must be boolean");
    return obj.at(key).get<bool>();
}

int main(int argc, char **argv)
{
    if (argc != 7) {
        std::cerr << "usage: cut-plane case.json input.3mf resources-dir data-dir output.3mf output.json\n";
        return 2;
    }

    Json result = {
        {"schema", 10},
        {"source_pin", "3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a"},
        {"object_index", 0},
        {"instance_index", 0},
        {"ok", false},
    };
    try {
        const Json request = Json::parse(read_bytes(argv[1]));
        require_keys(request,
            {"operation", "plane", "upper", "lower", "to_parts", "keep_paint", "snap"},
            {"connectors", "copies", "groove", "slice", "move_lower", "selected"});
        const std::string operation = request.at("operation").get<std::string>();
        if (operation != "plane" && operation != "groove" && operation != "contour")
            throw std::runtime_error("operation must be plane, groove or contour");
        if (operation == "contour" && !request.contains("selected"))
            throw std::runtime_error("missing key: selected");
        const Json &plane_json = request.at("plane");
        require_keys(plane_json, {"center", "rotation_degrees"});
        const Json center_arr = array3(plane_json.at("center"), "plane.center");
        const Json degrees_arr = array3(plane_json.at("rotation_degrees"), "plane.rotation_degrees");
        const Json &upper_json = request.at("upper");
        const Json &lower_json = request.at("lower");
        require_keys(upper_json, {"keep", "place_on_cut", "flip"});
        require_keys(lower_json, {"keep", "place_on_cut", "flip"});
        const bool keep_upper = boolean(upper_json, "keep");
        const bool keep_lower = boolean(lower_json, "keep");
        const bool place_upper = boolean(upper_json, "place_on_cut");
        const bool place_lower = boolean(lower_json, "place_on_cut");
        const bool flip_upper = boolean(upper_json, "flip");
        const bool flip_lower = boolean(lower_json, "flip");
        const bool to_parts = boolean(request, "to_parts");
        const bool keep_paint = boolean(request, "keep_paint");
        const bool slice = request.value("slice", false);
        if (request.contains("slice") && !request.at("slice").is_boolean())
            throw std::runtime_error("slice must be boolean");
        const Json &snap_json = request.at("snap");
        require_keys(snap_json, {"space", "bulge"});
        const float snap_space = float(number(snap_json, "space"));
        const float snap_bulge = float(number(snap_json, "bulge"));
        if (operation == "groove" && request.contains("connectors"))
            throw std::runtime_error("connectors is only allowed with operation plane");
        if (operation == "plane" && request.contains("groove"))
            throw std::runtime_error("groove is only allowed with operation groove");
        if (operation == "groove" && !request.contains("groove"))
            throw std::runtime_error("missing key: groove");
        if (request.contains("move_lower"))
            array3(request.at("move_lower"), "move_lower");
        const Json connectors = request.value("connectors", Json::array());
        if (!connectors.is_array())
            throw std::runtime_error("connectors must be an array");
        for (const auto &item : connectors) {
            require_keys(item, {"type", "style", "shape", "position", "radius", "height",
                                "radius_tolerance", "height_tolerance", "z_angle"});
            array3(item.at("position"), "connector.position");
            for (const char *key : {"radius", "height", "radius_tolerance", "height_tolerance", "z_angle"})
                number(item, key);
            if (!item.at("type").is_string() || !item.at("style").is_string() || !item.at("shape").is_string())
                throw std::runtime_error("connector type, style and shape must be strings");
            connector_type(item.at("type").get<std::string>());
            connector_style(item.at("style").get<std::string>());
            connector_shape(item.at("shape").get<std::string>());
        }
        const Json copies = request.value("copies", Json::array());
        if (!copies.is_array())
            throw std::runtime_error("copies must be an array");
        for (const auto &copy : copies) {
            require_keys(copy, {"offset", "rotation_degrees", "mirror"});
            array3(copy.at("offset"), "copy.offset");
            array3(copy.at("rotation_degrees"), "copy.rotation_degrees");
            array3(copy.at("mirror"), "copy.mirror");
        }
        if (request.contains("groove")) {
            const Json &groove = request.at("groove");
            require_keys(groove, {"inverse_zoom", "depth", "width", "flaps_angle_degrees", "angle_degrees",
                                  "depth_tolerance", "width_tolerance", "count", "gap"});
            for (const char *key : {"inverse_zoom", "depth", "width", "flaps_angle_degrees", "angle_degrees",
                                    "depth_tolerance", "width_tolerance", "count", "gap"})
                number(groove, key);
        }

        const double bed_z = center_arr[2].get<double>();
        result["operation"] = operation;
        result["bed_z"] = bed_z;
        result["input_sha1"] = sha1_bytes(read_bytes(argv[2]));
        set_resources_dir(argv[3]);
        set_data_dir(argv[4]);
        set_temporary_dir(argv[4]);

        DynamicPrintConfig config;
        ConfigSubstitutionContext substitutions{ForwardCompatibilitySubstitutionRule::Enable};
        En3mfType origin = En3mfType::From_Other;
        Semver version;
        PlateDataPtrs plates;
        std::vector<Preset *> presets;
        Model model = Model::read_from_archive(
            argv[2], &config, &substitutions, origin,
            LoadStrategy::LoadModel | LoadStrategy::LoadConfig | LoadStrategy::CheckVersion,
            &plates, &presets, &version);
        for (Preset *preset : presets)
            delete preset;
        for (PlateData *plate : plates)
            delete plate;

        if (config.empty() || model.objects.empty())
            throw std::runtime_error("fixture must contain embedded settings and an object");
        ModelObject *source = model.objects.front();
        for (const auto &copy : copies) {
            const auto offset = copy.at("offset").get<std::array<double, 3>>();
            const auto angles = copy.at("rotation_degrees").get<std::array<double, 3>>();
            const auto mirror = copy.at("mirror").get<std::array<double, 3>>();
            ModelInstance *instance = source->add_instance(*source->instances.front());
            instance->set_offset(Vec3d(offset[0], offset[1], offset[2]));
            instance->set_rotation(Vec3d(angles[0], angles[1], angles[2]) * (PI / 180.));
            instance->set_mirror(Vec3d(mirror[0], mirror[1], mirror[2]));
        }
        source->invalidate_bounding_box();

        const Vec3d offset = source->instances.front()->get_offset();
        const Vec3d degrees(degrees_arr[0].get<double>(), degrees_arr[1].get<double>(), degrees_arr[2].get<double>());
        const Transform3d rotation = Geometry::rotation_transform(degrees * (PI / 180.));
        const Vec3d center(center_arr[0].get<double>(), center_arr[1].get<double>(), center_arr[2].get<double>());
        const Transform3d frame = Geometry::translation_transform(center - offset) * rotation;
        const Vec3d normal = rotation.linear() * Vec3d::UnitZ();
        result["instance_offset"] = {offset.x(), offset.y(), offset.z()};
        result["plane_center"] = {center.x(), center.y(), center.z()};
        result["plane_normal"] = {normal.x(), normal.y(), normal.z()};
        result["rotation_degrees"] = {degrees.x(), degrees.y(), degrees.z()};
        result["cut_frame"] = matrix_json(frame);
        using Attribute = ModelObjectCutAttribute;
        auto only_if = [](bool condition, Attribute attribute) {
            return condition ? ModelObjectCutAttributes(attribute) : ModelObjectCutAttributes();
        };
        CutObjectBase cut_id = source->cut_id;
        ModelObjectPtrs cut_objects;
        std::unique_ptr<Cut> cut;
        GLGizmoCut3D gizmo;
        gizmo.m_rotation_m = rotation;
        gizmo.m_cut_normal = normal;
        gizmo.m_snap_space_proportion = snap_space;
        gizmo.m_snap_bulge_proportion = snap_bulge;
        const bool has_connectors = operation != "groove" && !connectors.empty();
        int dowels_count = 0;
        if (has_connectors && operation == "plane") {
            for (const auto &item : connectors) {
                const auto pos = item.at("position").get<std::array<double, 3>>();
                CutConnector connector;
                connector.pos = Vec3d(pos[0], pos[1], pos[2]);
                connector.rotation_m = rotation;
                connector.radius = item.at("radius").get<float>();
                connector.height = item.at("height").get<float>();
                connector.radius_tolerance = item.at("radius_tolerance").get<float>();
                connector.height_tolerance = item.at("height_tolerance").get<float>();
                connector.z_angle = item.at("z_angle").get<float>();
                connector.attribs = CutConnectorAttributes(
                    connector_type(item.at("type").get<std::string>()),
                    connector_style(item.at("style").get<std::string>()),
                    connector_shape(item.at("shape").get<std::string>()));
                source->cut_connectors.push_back(connector);
            }
            gizmo.apply_connectors_in_model(source, dowels_count);
            result["stored_connectors"] = connectors.size();
            result["dowels_count"] = dowels_count;
        }
        const ModelObjectCutAttributes attributes =
            only_if(has_connectors ? true : keep_upper, Attribute::KeepUpper) |
            only_if(has_connectors ? true : keep_lower, Attribute::KeepLower) |
            only_if(has_connectors ? false : to_parts, Attribute::KeepAsParts) |
            only_if(place_upper, Attribute::PlaceOnCutUpper) |
            only_if(place_lower, Attribute::PlaceOnCutLower) |
            only_if(flip_upper, Attribute::FlipUpper) |
            only_if(flip_lower, Attribute::FlipLower) |
            only_if(dowels_count > 0, Attribute::CreateDowels) |
            only_if(!has_connectors && operation == "plane" && source->cut_id.id().invalid(), Attribute::InvalidateCutInfo) |
            only_if(keep_paint, Attribute::KeepPaint);
        Json attr_list = Json::array();
        for (auto [flag, name] : {std::pair{Attribute::KeepUpper, "KeepUpper"},
                                  {Attribute::KeepLower, "KeepLower"},
                                  {Attribute::KeepAsParts, "KeepAsParts"},
                                  {Attribute::PlaceOnCutUpper, "PlaceOnCutUpper"},
                                  {Attribute::PlaceOnCutLower, "PlaceOnCutLower"},
                                  {Attribute::FlipUpper, "FlipUpper"},
                                  {Attribute::FlipLower, "FlipLower"},
                                  {Attribute::CreateDowels, "CreateDowels"},
                                  {Attribute::InvalidateCutInfo, "InvalidateCutInfo"},
                                  {Attribute::KeepPaint, "KeepPaint"}})
            if (attributes.has(flag))
                attr_list.push_back(name);
        result["attributes"] = attr_list;

        if (operation == "plane") {
            update_object_cut_id(source->cut_id, attributes, dowels_count);
            cut_id = source->cut_id;
            cut = std::make_unique<Cut>(source, 0, frame, attributes);
            cut_objects = cut->perform_with_plane();
            result["entry"] = "Cut::perform_with_plane";
            result["cut_z"] = 0.;
            result["keep_paint"] = keep_paint;
        } else if (operation == "contour") {
            Cut selection_cut(source, 0, frame);
            Model split_model;
            split_model.add_object(*selection_cut.perform_with_plane().front());
            ModelObject *cut_mo = split_model.objects.front();
            for (int id = int(cut_mo->volumes.size()) - 1; id >= 0; --id)
                if (cut_mo->volumes[id]->is_splittable())
                    cut_mo->volumes[id]->split(1, false);
            const Json &selected = request.at("selected");
            if (!selected.is_array() || selected.size() != cut_mo->volumes.size())
                throw std::runtime_error("selected must have one boolean per cut part");
            std::vector<Cut::Part> parts;
            for (size_t id = 0; id < cut_mo->volumes.size(); ++id)
                parts.push_back({selected[id].get<bool>(), !cut_mo->volumes[id]->is_model_part()});
            if (has_connectors) {
                for (const auto &item : connectors) {
                    const auto pos = item.at("position").get<std::array<double, 3>>();
                    CutConnector connector;
                    connector.pos = Vec3d(pos[0], pos[1], pos[2]);
                    connector.rotation_m = rotation;
                    connector.radius = item.at("radius").get<float>();
                    connector.height = item.at("height").get<float>();
                    connector.radius_tolerance = item.at("radius_tolerance").get<float>();
                    connector.height_tolerance = item.at("height_tolerance").get<float>();
                    connector.z_angle = item.at("z_angle").get<float>();
                    connector.attribs = CutConnectorAttributes(
                        connector_type(item.at("type").get<std::string>()),
                        connector_style(item.at("style").get<std::string>()),
                        connector_shape(item.at("shape").get<std::string>()));
                    cut_mo->cut_connectors.push_back(connector);
                }
                gizmo.apply_connectors_in_model(cut_mo, dowels_count);
                result["stored_connectors"] = connectors.size();
                result["dowels_count"] = dowels_count;
            }
            update_object_cut_id(cut_mo->cut_id, attributes, dowels_count);
            cut_id = cut_mo->cut_id;
            cut = std::make_unique<Cut>(cut_mo, 0, frame, attributes);
            cut_objects = cut->perform_by_contour(source, parts, dowels_count);
            result["entry"] = "Cut::perform_by_contour";
            result["cut_z"] = 0.;
            result["keep_paint"] = keep_paint;
            result["selected_parts"] = selected;
        } else {
            const auto &input = request.at("groove");
            Cut::Groove groove;
            const float inverse_zoom = float(number(input, "inverse_zoom"));
            const float radius = float(source->bounding_box_exact().radius());
            groove.depth = float(number(input, "depth"));
            groove.width = float(number(input, "width"));
            groove.flaps_angle = float(number(input, "flaps_angle_degrees") * PI / 180.);
            groove.angle = float(number(input, "angle_degrees") * PI / 180.);
            groove.depth_tolerance = float(number(input, "depth_tolerance"));
            groove.width_tolerance = float(number(input, "width_tolerance"));
            const int groove_count = input.at("count").get<int>();
            const float groove_gap = float(number(input, "gap"));
            if (groove_count < 1 || groove_count > 100)
                throw std::runtime_error("Count outside GUI range");
            result["groove"] = {{"depth", groove.depth}, {"width", groove.width},
                                 {"flaps_angle_degrees", groove.flaps_angle * 180.f / float(PI)},
                                 {"angle_degrees", groove.angle * 180.f / float(PI)},
                                 {"depth_tolerance", groove.depth_tolerance}, {"width_tolerance", groove.width_tolerance},
                                 {"count", groove_count}, {"gap", groove_gap},
                                 {"inverse_zoom", inverse_zoom}, {"bbox_radius", radius},
                                 {"calculated_width", Cut::calculate_groove_width(groove, radius)}};
            const bool flaps_fit = -2.f * groove.depth / tan(groove.flaps_angle) <= groove.width;
            const Json hits = groove_line_hits(*source, Geometry::translation_transform(center) * rotation, groove, radius, groove_count, groove_gap);
            const bool admitted = flaps_fit && std::all_of(hits.begin(), hits.end(), [](const Json &hit) { return hit.get<bool>(); });
            result["admission"] = {{"flaps_fit", flaps_fit}, {"line_hits", hits}, {"allowed", admitted}};
            if (!admitted) {
                result["ok"] = true;
                std::ofstream(argv[6]) << result.dump(2) << '\n';
                return 0;
            }
            update_object_cut_id(source->cut_id, attributes, 0);
            cut_id = source->cut_id;
            cut = std::make_unique<Cut>(source, 0, frame, attributes);
            cut_objects = cut->perform_with_groove(groove, rotation, groove_count, groove_gap, radius);
            result["entry"] = "Cut::perform_with_groove";
            result["cut_z"] = 0.;
            result["keep_paint"] = keep_paint;
        }

        result["before_drop"] = Json::array();
        for (const ModelObject *object : cut_objects)
            result["before_drop"].push_back(object_json(*object));
        model.delete_object(size_t(0));
        for (const ModelObject *object : cut_objects)
            model.add_object(*object)->ensure_on_bed(false);
        synchronize_model_after_cut(model, cut_id);
        if (request.contains("move_lower") && model.objects.size() >= 2) {
            const auto move = request.at("move_lower").get<std::array<double, 3>>();
            ModelObject *lower = model.objects[1];
            ModelInstance *instance = lower->instances.front();
            instance->set_offset(instance->get_offset() + Vec3d(move[0], move[1], move[2]));
            lower->invalidate_bounding_box();
        }

        result["file_version"] = version.to_string();
        result["source_origin"] = static_cast<int>(origin);
        result["config_keys"] = config.keys();
        result["object_count"] = model.objects.size();
        result["objects"] = Json::array();
        size_t volume_count = 0;
        for (const ModelObject *object : model.objects) {
            result["objects"].push_back(object_json(*object));
            volume_count += object->volumes.size();
        }
        result["volume_count"] = volume_count;

        result["stage"] = "store_bbs_3mf";
        store_result(argv[5], model, config);
        const std::string project = read_bytes(argv[5]);
        result["project_sha1"] = sha1_bytes(project);

        result["path_conflict"] = nullptr;
        if (slice) {
            config.set_key_value("enable_prime_tower", new ConfigOptionBool(false));
            Print print;
            result["stage"] = "Print::apply";
            print.apply(model, config);
            result["stage"] = "Print::validate";
            std::vector<StringObjectException> warnings;
            const StringObjectException validation = print.validate(&warnings);
            if (!validation.string.empty())
                throw std::runtime_error(validation.string);
            print.set_status_silent();
            result["stage"] = "Print::process";
            print.process();
            result["stage"] = "Print::export_gcode";
            GCodeProcessorResult processed;
            const std::string gcode_request = std::string(argv[5]) + ".gcode";
            const std::string gcode_path = print.export_gcode(gcode_request, &processed, nullptr);
            const std::string gcode = read_bytes(gcode_path.c_str());
            if (gcode.empty())
                throw std::runtime_error("Print::export_gcode produced an empty file");
            result["gcode_path"] = gcode_path;
            result["gcode_bytes"] = gcode.size();
            result["gcode_sha1"] = sha1_bytes(gcode);
            if (const auto &hit = processed.conflict_result) {
                result["path_conflict"] = {
                    {"object_names", {hit->_objName1, hit->_objName2}},
                    {"bottom_z", hit->_height},
                };
            }
        }

        result["stage"] = "reopen_saved_3mf";
        std::ofstream(argv[6]) << result.dump(2) << '\n';
        DynamicPrintConfig reopened_config;
        PlateDataPtrs reopened_plates;
        std::vector<Preset *> reopened_presets;
        Semver reopened_version;
        Model reopened = Model::read_from_archive(
            argv[5], &reopened_config, &substitutions, origin,
            LoadStrategy::LoadModel | LoadStrategy::LoadConfig | LoadStrategy::CheckVersion,
            &reopened_plates, &reopened_presets, &reopened_version);
        for (Preset *preset : reopened_presets)
            delete preset;
        for (PlateData *plate : reopened_plates)
            delete plate;
        result["reopened_objects"] = Json::array();
        for (const ModelObject *object : reopened.objects)
            result["reopened_objects"].push_back(object_json(*object));
        result["diagnostic_archives"] = Json::array();
        for (size_t i = 0; i < model.objects.size(); ++i) {
            const std::string path = std::string(argv[5]) + ".member-" + std::to_string(i) + ".3mf";
            Model diagnostic;
            diagnostic.add_object(*model.objects[i]);
            store_result(path.c_str(), diagnostic, config);
            result["diagnostic_archives"].push_back(path);
        }
        result["ok"] = true;
    } catch (const std::exception &error) {
        result["exception"] = error.what();
        std::cerr << error.what() << '\n';
        std::ofstream(argv[6]) << result.dump(2) << '\n';
        return 1;
    }

    std::ofstream(argv[6]) << result.dump(2) << '\n';
    return 0;
}
