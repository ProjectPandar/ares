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
        const auto request = Json::parse(read_bytes(argv[1]));
        const std::string operation = request.value("operation", request.contains("groove") ? "groove" : "plane");
        const double bed_z = request.at("bed_z").get<double>();
        result["operation"] = operation;
        result["mode"] = request.at("name").get<std::string>();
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
        if (operation == "groove" && (source->instances.size() != 1 || source->volumes.size() != 1 || !source->volumes.front()->is_model_part()))
            throw std::runtime_error("fixture must contain exactly one solid volume and one instance");

        const Vec3d offset = source->instances.front()->get_offset();
        const auto angles = request.value("rotation_degrees", std::array<double, 3>{});
        const Vec3d degrees(angles[0], angles[1], angles[2]);
        const Transform3d rotation = Geometry::rotation_transform(degrees * (PI / 180.));
        const double local_x_shift = request.value("local_x_shift", 0.);
        const double normal_shift = request.value("normal_shift", 0.);
        if (!std::isfinite(local_x_shift) || !std::isfinite(normal_shift))
            throw std::runtime_error("cut shifts must be finite");
        const Vec3d center = Vec3d(offset.x(), offset.y(), bed_z) +
            (rotation.linear() * Vec3d::UnitX()).normalized() * local_x_shift +
            (rotation.linear() * Vec3d::UnitZ()).normalized() * normal_shift;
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
        if (operation == "plane") {
            const bool stored = request.contains("connectors");
            GLGizmoCut3D gizmo;
            gizmo.m_rotation_m = rotation;
            gizmo.m_cut_normal = normal;
            gizmo.m_snap_space_proportion = request.value("snap_space_proportion", 0.3f);
            gizmo.m_snap_bulge_proportion = request.value("snap_bulge_proportion", 0.15f);
            int dowels_count = request.value("dowels_count", 0);
            if (stored) {
                for (const auto &item : request.at("connectors")) {
                    const auto pos = item.at("position").get<std::array<double, 3>>();
                    const auto attr = item.at("attributes");
                    CutConnector connector;
                    connector.pos = Vec3d(pos[0], pos[1], pos[2]);
                    connector.rotation_m = rotation;
                    connector.radius = item.at("radius").get<float>();
                    connector.height = item.at("height").get<float>();
                    connector.radius_tolerance = item.at("radius_tolerance").get<float>();
                    connector.height_tolerance = item.at("height_tolerance").get<float>();
                    connector.z_angle = item.value("z_angle", 0.f);
                    connector.attribs = CutConnectorAttributes(
                        CutConnectorType(attr.at("type").get<int>()),
                        CutConnectorStyle(attr.at("style").get<int>()),
                        CutConnectorShape(attr.at("shape").get<int>()));
                    source->cut_connectors.push_back(connector);
                }
                gizmo.apply_connectors_in_model(source, dowels_count);
                result["stored_connectors"] = request.at("connectors").size();
                result["dowels_count"] = dowels_count;
            }
            const bool has_connectors = stored || request.value("has_connectors", false);
            const bool keep_upper = has_connectors ? true : request.value("keep_upper", true);
            const bool keep_lower = has_connectors ? true : request.value("keep_lower", true);
            const bool keep_as_parts = has_connectors ? false : request.value("keep_as_parts", false);
            const bool keep_paint = request.value("keep_paint", false);
            const bool invalidate = !has_connectors && source->cut_id.id().invalid();
            const ModelObjectCutAttributes attributes =
                only_if(keep_upper, Attribute::KeepUpper) |
                only_if(keep_lower, Attribute::KeepLower) |
                only_if(keep_as_parts, Attribute::KeepAsParts) |
                only_if(request.value("place_on_cut_upper", true), Attribute::PlaceOnCutUpper) |
                only_if(request.value("place_on_cut_lower", false), Attribute::PlaceOnCutLower) |
                only_if(request.value("flip_upper", false), Attribute::FlipUpper) |
                only_if(request.value("flip_lower", false), Attribute::FlipLower) |
                only_if(dowels_count > 0, Attribute::CreateDowels) |
                only_if(invalidate, Attribute::InvalidateCutInfo) |
                only_if(keep_paint, Attribute::KeepPaint);
            const int connectors_delta = request.value("connectors_cnt_delta", 0);
            if (connectors_delta > 0)
                source->cut_id.increase_connectors_cnt(static_cast<size_t>(connectors_delta));
            update_object_cut_id(source->cut_id, attributes, dowels_count);
            cut_id = source->cut_id;
            cut = std::make_unique<Cut>(source, 0, frame, attributes);
            cut_objects = cut->perform_with_plane();
            result["entry"] = "Cut::perform_with_plane";
            result["cut_z"] = 0.;
            result["keep_paint"] = keep_paint;
        } else {
            const bool keep_paint = request.value("keep_paint", false);
            const ModelObjectCutAttributes attributes = Attribute::KeepUpper |
                                                         Attribute::KeepLower |
                                                         Attribute::PlaceOnCutUpper |
                                                         only_if(keep_paint, Attribute::KeepPaint);
            const auto &input = request.at("groove");
            Cut::Groove groove;
            const float inverse_zoom = request.at("inverse_zoom").get<float>();
            const float default_depth = std::max(1.f, 0.5f * float(32. * inverse_zoom));
            const float radius = float(source->bounding_box_exact().radius());
            groove.depth = input.value("depth", default_depth);
            groove.width = input.value("width", 4.f * default_depth);
            groove.flaps_angle = input.contains("flaps_angle_degrees") ?
                float(input.at("flaps_angle_degrees").get<double>() * PI / 180.) : float(PI) / 3.f;
            groove.angle = float(input.value("angle_degrees", 0.) * PI / 180.);
            groove.depth_tolerance = input.value("depth_tolerance", 0.1f);
            groove.width_tolerance = input.value("width_tolerance", 0.1f);
            const int groove_count = input.value("count", 1);
            const float groove_gap = input.value("gap", 10.f);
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
            result["attributes"] = {"KeepUpper", "KeepLower", "PlaceOnCutUpper"};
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
        // Plater::apply_cut_object_to_model loads with auto_drop=true and allow_negative_z=false.
        for (const ModelObject *object : cut_objects)
            model.add_object(*object)->ensure_on_bed(false);
        synchronize_model_after_cut(model, cut_id);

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
