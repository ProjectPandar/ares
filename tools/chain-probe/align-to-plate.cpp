#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"
#include "libslic3r/Format/bbs_3mf.hpp"
#include "libslic3r/GCode/GCodeProcessor.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/Print.hpp"
#include "libslic3r/Preset.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "libslic3r/Utils.hpp"
#include <boost/uuid/detail/sha1.hpp>
#include <nlohmann/json.hpp>
#include <tbb/global_control.h>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <iterator>
#include <sstream>
#include <stdexcept>
#include <string>
#include <limits>
#include <vector>

using namespace Slic3r;
using Json = nlohmann::json;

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
    boost::uuids::detail::sha1::digest_type digest;
    hash.get_digest(digest);
    std::ostringstream out;
    out << std::hex << std::setfill('0');
    for (auto part : digest)
        out << std::setw(2) << static_cast<unsigned int>(part);
    return out.str();
}

static std::string digest_hex(boost::uuids::detail::sha1::digest_type &digest)
{
    std::ostringstream out;
    out << std::hex << std::setfill('0');
    for (auto part : digest)
        out << std::setw(2) << static_cast<unsigned int>(part);
    return out.str();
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
    boost::uuids::detail::sha1::digest_type digest;
    hash.get_digest(digest);
    return digest_hex(digest);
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

static Json object_json(const ModelObject &object)
{
    Json volumes = Json::array();
    for (const ModelVolume *volume : object.volumes) {
        const indexed_triangle_set &mesh = volume->mesh().its;
        const auto bounds = volume->mesh().transformed_bounding_box(object.instances.front()->get_matrix() * volume->get_matrix());
        volumes.push_back({
            {"name", volume->name},
            {"type", static_cast<int>(volume->type())},
            {"vertices", mesh.vertices.size()},
            {"triangles", mesh.indices.size()},
            {"mesh_sha1_f32le_indices_u32le", mesh_sha1(mesh)},
            {"transform", matrix_json(volume->get_matrix())},
            {"bed_bounds", {{bounds.min.x(), bounds.max.x()}, {bounds.min.y(), bounds.max.y()},
                            {bounds.min.z(), bounds.max.z()}}},
        });
    }
    Json instances = Json::array();
    for (const ModelInstance *instance : object.instances)
        instances.push_back(matrix_json(instance->get_matrix()));
    return {{"name", object.name}, {"volumes", volumes}, {"instances", instances},
            {"bed_z_min", object.min_z()}, {"bed_z_max", object.max_z()}};
}

static void store_project(const char *path, Model &model, DynamicPrintConfig &config)
{
    PlateData plate;
    plate.plate_index = 0;
    for (int object = 0; object < static_cast<int>(model.objects.size()); ++object)
        plate.objects_and_instances.emplace_back(object, 0);
    StoreParams params;
    params.path = path;
    params.model = &model;
    params.config = &config;
    params.plate_data_list = {&plate};
    params.strategy = SaveStrategy::Silence | SaveStrategy::SplitModel;
    if (!store_bbs_3mf(params))
        throw std::runtime_error("store_bbs_3mf failed");
}

static Model load_model(const char *path, DynamicPrintConfig &config, En3mfType &origin, Semver &version)
{
    ConfigSubstitutionContext substitutions{ForwardCompatibilitySubstitutionRule::Enable};
    PlateDataPtrs plates;
    std::vector<Preset *> presets;
    Model model = Model::read_from_archive(
        path, &config, &substitutions, origin,
        LoadStrategy::LoadModel | LoadStrategy::LoadConfig | LoadStrategy::CheckVersion,
        &plates, &presets, &version);
    for (Preset *preset : presets)
        delete preset;
    for (PlateData *plate : plates)
        delete plate;
    return model;
}

// Whole-object world bbox (Selection::get_bounding_box, model parts only).
static BoundingBoxf3 object_world_bbox(const ModelObject &object)
{
    BoundingBoxf3 bbox;
    for (const ModelInstance *instance : object.instances) {
        for (const ModelVolume *volume : object.volumes) {
            if (!volume->is_model_part())
                continue;
            bbox.merge(volume->mesh().transformed_bounding_box(instance->get_matrix() * volume->get_matrix()));
        }
    }
    return bbox;
}

static Json bbox_json(const BoundingBoxf3 &bbox)
{
    return {{"min", {bbox.min.x(), bbox.min.y(), bbox.min.z()}},
            {"max", {bbox.max.x(), bbox.max.y(), bbox.max.z()}},
            {"center", {(bbox.min.x() + bbox.max.x()) * 0.5, (bbox.min.y() + bbox.max.y()) * 0.5,
                        (bbox.min.z() + bbox.max.z()) * 0.5}}};
}

// Plate 0 centre origin (PartPlate.cpp:4258-4268): centre of the printable_area box.
static Vec3d plate0_center(const DynamicPrintConfig &config, Json *bed_shape_json)
{
    const Points bed = get_bed_shape(config);
    if (bed.empty())
        throw std::runtime_error("project config has no printable_area");
    double min_x = unscale<double>(bed.front().x()), max_x = min_x;
    double min_y = unscale<double>(bed.front().y()), max_y = min_y;
    Json points = Json::array();
    for (const auto &point : bed) {
        const double x = unscale<double>(point.x()), y = unscale<double>(point.y());
        points.push_back({x, y});
        min_x = std::min(min_x, x); max_x = std::max(max_x, x);
        min_y = std::min(min_y, y); max_y = std::max(max_y, y);
    }
    if (bed_shape_json != nullptr)
        *bed_shape_json = points;
    return Vec3d((min_x + max_x) * 0.5, (min_y + max_y) * 0.5, 0.0);
}

// Selection world bbox: union of selected objects' world bboxes (Selection.cpp:994-1006).
static BoundingBoxf3 selection_world_bbox(const Model &model)
{
    BoundingBoxf3 bbox;
    for (const ModelObject *object : model.objects) {
        const BoundingBoxf3 one = object_world_bbox(*object);
        bbox.merge(one);
    }
    return bbox;
}
// Per-instance world bbox (instance_box_in_frame, identity basis, GLGizmoAlignment.cpp:33-44).
static BoundingBoxf3 instance_world_bbox(const ModelObject &object, size_t inst_idx)
{
    BoundingBoxf3 bbox;
    const ModelInstance *instance = object.instances[inst_idx];
    for (const ModelVolume *volume : object.volumes) {
        if (!volume->is_model_part())
            continue;
        bbox.merge(volume->mesh().transformed_bounding_box(instance->get_matrix() * volume->get_matrix()));
    }
    return bbox;
}

// Align to plate (Move gizmo panel "Plate" mode, GizmoObjectManipulation.cpp:954-975,
// :1009; the object menu stays align_parent=false, GUI_Factories.cpp:2429-2435).
// Extremum: align_objects_generic align_parent branch (:280-326), shared
// displacement gated at 1e-6. Centre: align_to_center align_parent branch
// (:142-181), shared displacement ungated. Parent box (get_parent_box
// :664-691): plate box +-SceneEpsilon, max.z from the union box, 0.1 inset.
static double axis_coord(const BoundingBoxf3 &box, int axis, const char *kind)
{
    const double lo = axis == 0 ? box.min.x() : (axis == 1 ? box.min.y() : box.min.z());
    const double hi = axis == 0 ? box.max.x() : (axis == 1 ? box.max.y() : box.max.z());
    if (std::string(kind) == "min")
        return lo;
    if (std::string(kind) == "max")
        return hi;
    return (lo + hi) * 0.5;
}

static BoundingBoxf3 plate_parent_box(const DynamicPrintConfig &config, const BoundingBoxf3 &union_box)
{
    const Points bed = get_bed_shape(config);
    if (bed.empty())
        throw std::runtime_error("project config has no printable_area");
    double min_x = unscale<double>(bed.front().x()), max_x = min_x;
    double min_y = unscale<double>(bed.front().y()), max_y = min_y;
    for (const auto &point : bed) {
        const double x = unscale<double>(point.x()), y = unscale<double>(point.y());
        min_x = std::min(min_x, x); max_x = std::max(max_x, x);
        min_y = std::min(min_y, y); max_y = std::max(max_y, y);
    }
    const double eps = 1e-4; // SceneEpsilon (BuildVolume.hpp:110)
    BoundingBoxf3 box(Vec3d(min_x - eps, min_y - eps, -eps), Vec3d(max_x + eps, max_y + eps, 0.0));
    box.max.z() = union_box.max.z();
    box.min += Vec3d(0.1, 0.1, 0.1);
    box.max -= Vec3d(0.1, 0.1, 0.1);
    return box;
}

static Json align_to_plate(Model &model, const DynamicPrintConfig &config, const char *mode_name,
                           const char *align_type, int axis, const char *kind, bool gated_1e6)
{
    if (axis == 2)
        throw std::runtime_error("can_align refused: aligning to the plate is available in X and Y only");
    const BoundingBoxf3 before = selection_world_bbox(model);
    const BoundingBoxf3 parent = plate_parent_box(config, before);
    const double reference = axis_coord(parent, axis, kind);
    const double current = axis_coord(before, axis, kind);
    const double offset = reference - current;
    Vec3d shared = Vec3d::Zero();
    shared[axis] = offset;
    const bool applied = !gated_1e6 || shared.norm() > 1e-6;
    Json list = Json::array();
    size_t count = 0;
    for (size_t o = 0; o < model.objects.size(); ++o)
        for (size_t i = 0; i < model.objects[o]->instances.size(); ++i) {
            BoundingBoxf3 bb = instance_world_bbox(*model.objects[o], i);
            const Vec3d disp = applied ? shared : Vec3d::Zero();
            list.push_back({{"object", o}, {"instance", i},
                            {"displacement", {disp.x(), disp.y(), disp.z()}}, {"before", bbox_json(bb)}});
            if (applied)
                model.objects[o]->translate_instance(i, shared);
            ++count;
        }
    if (count < 1)
        throw std::runtime_error("can_align refused: align to plate requires at least one selected instance");
    return {{"align_to_plate", align_type}, {"mode", mode_name}, {"axis", axis}, {"kind", kind},
            {"gated_1e6", gated_1e6}, {"applied", applied}, {"entries", list},
            {"before", bbox_json(before)}, {"parent_box", bbox_json(parent)},
            {"reference_coord", reference}, {"union_coord", current},
            {"shared_displacement", {shared.x(), shared.y(), shared.z()}},
            {"after", bbox_json(selection_world_bbox(model))},
            {"objects_selected", model.objects.size()}};
}

static Json model_json(const Model &model)
{
    Json objects = Json::array();
    size_t volumes = 0;
    for (const ModelObject *object : model.objects) {
        objects.push_back(object_json(*object));
        volumes += object->volumes.size();
    }
    return {{"object_count", model.objects.size()}, {"volume_count", volumes}, {"objects", objects}};
}

static Json slice_whole(Model model, const DynamicPrintConfig &config, const std::string &path)
{
    DynamicPrintConfig print_config = DynamicPrintConfig::full_print_config();
    print_config.apply(config);
    // Mirror the per-nozzle auto-map default when the stored config leaves it empty.
    {
        auto *ams = print_config.option<ConfigOptionStrings>("extruder_ams_count", true);
        const auto *nozzles = print_config.option<ConfigOptionFloats>("nozzle_diameter");
        if (ams->values.empty() && nozzles != nullptr)
            ams->values.assign(nozzles->values.size(), "1#0|4#1");
    }
    Print print;
    for (ModelObject *object : model.objects)
        print.auto_assign_extruders(object);
    print.apply(model, print_config);
    std::vector<StringObjectException> warnings;
    const StringObjectException validation = print.validate(&warnings);
    for (const auto &warning : warnings)
        std::cerr << warning.string << '\n';
    if (!validation.string.empty())
        throw std::runtime_error(validation.string);
    print.set_status_silent();
    print.process();
    GCodeProcessorResult processed;
    const std::string gcode_path = print.export_gcode(path.c_str(), &processed, nullptr);
    const std::string gcode = read_bytes(gcode_path.c_str());
    if (gcode.empty())
        throw std::runtime_error("Print::export_gcode produced an empty file");
    return {{"label", "whole"}, {"path", gcode_path}, {"bytes", gcode.size()},
            {"sha1", sha1_bytes(gcode)}};
}

int main(int argc, char **argv)
{
    if (argc != 8) {
        std::cerr << "usage: align-to-plate-actions control|align-left-to-plate|align-right-to-plate|align-front-to-plate|align-back-to-plate|align-centerx-to-plate|align-centery-to-plate input.3mf resources data-dir output.3mf output.gcode output.json\n";
        return 2;
    }
    const tbb::global_control lanes(tbb::global_control::max_allowed_parallelism, 4);
    const std::string mode = argv[1];
    if (mode != "control" && mode != "align-left-to-plate" && mode != "align-right-to-plate" && mode != "align-front-to-plate" && mode != "align-back-to-plate" && mode != "align-centerx-to-plate" && mode != "align-centery-to-plate")
        return 2;
    Json result = {{"schema", 1}, {"source_pin", "40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19"},
                   {"mode", mode}, {"ok", false}};
    try {
        set_resources_dir(argv[3]);
        set_data_dir(argv[4]);
        set_temporary_dir(argv[4]);
        result["input_sha1"] = sha1_bytes(read_bytes(argv[2]));
        DynamicPrintConfig config;
        En3mfType origin = En3mfType::From_Other;
        Semver version;
        Model model = load_model(argv[2], config, origin, version);
        if (model.objects.empty() || model.objects.front()->instances.empty() ||
            model.objects.front()->volumes.empty())
            throw std::runtime_error("fixture must contain at least one object with instances and volumes");
        Json bed_shape;
        const Vec3d target = plate0_center(config, &bed_shape);
        result["bed_shape"] = bed_shape;
        result["plate0_center"] = {target.x(), target.y(), target.z()};
        result["before_action"] = model_json(model);
        if (mode == "align-left-to-plate")
            result["align_to_plate"] = align_to_plate(model, config, "align-left-to-plate", "X_MIN", 0, "min", true);
        else if (mode == "align-right-to-plate")
            result["align_to_plate"] = align_to_plate(model, config, "align-right-to-plate", "X_MAX", 0, "max", true);
        else if (mode == "align-front-to-plate")
            result["align_to_plate"] = align_to_plate(model, config, "align-front-to-plate", "Y_MIN", 1, "min", true);
        else if (mode == "align-back-to-plate")
            result["align_to_plate"] = align_to_plate(model, config, "align-back-to-plate", "Y_MAX", 1, "max", true);
        else if (mode == "align-centerx-to-plate")
            result["align_to_plate"] = align_to_plate(model, config, "align-centerx-to-plate", "CENTER_X", 0, "center", false);
        else if (mode == "align-centery-to-plate")
            result["align_to_plate"] = align_to_plate(model, config, "align-centery-to-plate", "CENTER_Y", 1, "center", false);
        config.set_key_value("enable_prime_tower", new ConfigOptionBool(false));
        result["version"] = version.to_string();
        result["source_origin"] = static_cast<int>(origin);
        result["after_action"] = model_json(model);
        store_project(argv[5], model, config);
        result["stored_sha1"] = sha1_bytes(read_bytes(argv[5]));

        DynamicPrintConfig stored_config;
        En3mfType stored_origin = En3mfType::From_Other;
        Semver stored_version;
        std::cerr << "stage=reopen.begin\n";
        Model stored_model = load_model(argv[5], stored_config, stored_origin, stored_version);
        std::cerr << "stage=reopen.done\n";
        result["reopened"] = model_json(stored_model);

        // Slice the in-memory model (the GUI never serializes; the
        // text round-trip rounds the inset coordinates).
        std::cerr << "stage=print.process whole\n";
        result["slices"] = Json::array({slice_whole(model, config, argv[6])});
        result["ok"] = true;
    } catch (const std::exception &error) {
        result["exception"] = error.what();
        std::cerr << error.what() << '\n';
        std::ofstream(argv[7]) << result.dump(2) << '\n';
        return 1;
    }
    std::ofstream(argv[7]) << result.dump(2) << '\n';
    return 0;
}
