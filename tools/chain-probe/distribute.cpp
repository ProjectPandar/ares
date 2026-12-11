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

// Whole-selection world bounding box of one object, as Selection::get_bounding_box
// reports it for a fully selected object (model-part volumes through the
// instance x volume matrices).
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

// Plate 0 centre origin: PartPlate::get_center_origin (PartPlate.cpp:4258-4268)
// is the centre of the plate bounding box. For the single standard plate in
// this fixture that box is the printable_area polygon box (get_bed_shape,
// PrintConfig.cpp:13810) from the project config.
static Vec3d plate0_center(const DynamicPrintConfig &config, Json *bed_shape_json)
{
    const Points bed = get_bed_shape(config);
    if (bed.empty())
        throw std::runtime_error("project config has no printable_area");
    double min_x = unscale<double>(bed.front().x()), max_x = min_x;
    double min_y = unscale<double>(bed.front().y()), max_y = min_y;
    Json points = Json::array();
    for (const auto &point : bed) {
        const double x = unscale<double>(point.x());
        const double y = unscale<double>(point.y());
        points.push_back({x, y});
        min_x = std::min(min_x, x);
        max_x = std::max(max_x, x);
        min_y = std::min(min_y, y);
        max_y = std::max(max_y, y);
    }
    if (bed_shape_json != nullptr)
        *bed_shape_json = points;
    return Vec3d((min_x + max_x) * 0.5, (min_y + max_y) * 0.5, 0.0);
}

// Selection world bounding box: the union of every selected object's
// world bbox, as Selection::get_bounding_box reports it for fully selected
// objects (Selection.cpp:994-1006).
static BoundingBoxf3 selection_world_bbox(const Model &model)
{
    BoundingBoxf3 bbox;
    for (const ModelObject *object : model.objects) {
        const BoundingBoxf3 one = object_world_bbox(*object);
        bbox.merge(one);
    }
    return bbox;
}


// Per-instance world bbox: model-part volumes through instance x volume
// matrices (instance_box_in_frame with identity basis, GLGizmoAlignment.cpp:33-44).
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

// Reproduces the model-data half of "Distribute left-right" (DISTRIBUTE_X)
// and "Distribute front-back" (DISTRIBUTE_Y) for a whole-instance
// multi-object selection, world axes (menu path, m_object_cs=false):
//   GUI_Factories.cpp:2229/2255 append_menu_item_align_distribute in the
//   multi-selection menus, items at :2445 (DISTRIBUTE_X) / :2446
//   (DISTRIBUTE_Y) -> GLGizmoAlignment::distribute_objects
//   (GLGizmoAlignment.cpp:78-94) -> distribute_x/distribute_y (:249-266)
//   -> distribute_objects_generic (:447-531), objects branch (:498-531):
//   sort selected (object, instance) entries by bbox center on the axis
//   (get_coord = obj.center.x()/:258-266 or .y()/:249-257, center from
//   get_selected_objects_info :594-618 over instance_box_in_frame :33-44);
//   min_coord/max_coord are the first/last sorted centers, interval =
//   (max-min)/(n-1); interior entries i=1..n-2 only move to
//   min_coord + i*interval when |offset| > 1e-6 (:520-533), endpoints
//   never move. Applied via apply_transformation (:704-707) =
//   Selection::translate, then finish_operation/do_move writes back as
//   ModelObject::translate_instance (Model.cpp:1930-1935).
//   Fixture min z = 0, so do_move drop changes nothing. GUI-only skipped.
static Json distribute_objects(Model &model, int axis)
{
    const BoundingBoxf3 before = selection_world_bbox(model);
    struct Entry { size_t object; size_t instance; BoundingBoxf3 bbox; double coord; double disp; };
    std::vector<Entry> entries;
    for (size_t o = 0; o < model.objects.size(); ++o) {
        ModelObject *object = model.objects[o];
        for (size_t i = 0; i < object->instances.size(); ++i) {
            BoundingBoxf3 bb = instance_world_bbox(*object, i);
            const double coord = axis == 0 ? bb.center().x() : bb.center().y();
            entries.push_back({o, i, bb, coord, 0.0});
        }
    }
    if (entries.size() < 3)
        throw std::runtime_error("distribute requires at least three selected instances");
    std::vector<Entry> sorted = entries;
    std::sort(sorted.begin(), sorted.end(), [axis](const Entry& a, const Entry& b) {
        return axis == 0 ? a.bbox.center().x() < b.bbox.center().x() : a.bbox.center().y() < b.bbox.center().y();
    });
    const double min_coord = sorted.front().coord;
    const double max_coord = sorted.back().coord;
    const double total_distance = max_coord - min_coord;
    const double interval = sorted.size() > 1 ? total_distance / (sorted.size() - 1) : 0.0;
    Json list = Json::array();
    for (size_t idx = 0; idx < sorted.size(); ++idx) {
        auto &e = sorted[idx];
        double target = e.coord;
        if (idx >= 1 && idx < sorted.size() - 1) {
            target = min_coord + static_cast<double>(idx) * interval;
            e.disp = target - e.coord;
            if (std::abs(e.disp) > 1e-6) {
                model.objects[e.object]->translate_instance(e.instance, Vec3d(axis==0?e.disp:0.0, axis==1?e.disp:0.0, 0.0));
            } else {
                e.disp = 0.0;
            }
        }
        Json b = bbox_json(e.bbox);
        Json disp = {0.0, 0.0, 0.0};
        disp[axis] = e.disp;
        list.push_back({{"object", e.object}, {"instance", e.instance}, {"sorted_index", idx},
                        {"bbox_min_x", e.bbox.min.x()}, {"bbox_max_x", e.bbox.max.x()},
                        {"bbox_min_y", e.bbox.min.y()}, {"bbox_max_y", e.bbox.max.y()},
                        {"bbox_center_x", e.bbox.center().x()}, {"bbox_center_y", e.bbox.center().y()},
                        {"target_coord", target},
                        {"displacement", disp}, {"before", b}});
    }
    const BoundingBoxf3 after = selection_world_bbox(model);
    Json result = {{"distribute", axis == 0 ? "DISTRIBUTE_X" : "DISTRIBUTE_Y"}, {"entries_sorted", list},
                   {"before", bbox_json(before)}, {"after", bbox_json(after)},
                   {"objects_selected", model.objects.size()},
                   {"min_coord", min_coord}, {"max_coord", max_coord}, {"interval", interval}};
    result[axis == 0 ? "min_center_x" : "min_center_y"] = min_coord;
    result[axis == 0 ? "max_center_x" : "max_center_y"] = max_coord;
    return result;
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
    // GUI preset composition populates extruder_ams_count from the printer preset
    // (PresetBundle.cpp:5842); mirror the per-nozzle auto-map default
    // (OrcaSlicer.cpp:6937-6969) when the stored config leaves it empty.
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
        std::cerr << "usage: distribute-actions control|distribute-x|distribute-y input.3mf resources data-dir output.3mf output.gcode output.json\n";
        return 2;
    }
    const tbb::global_control lanes(tbb::global_control::max_allowed_parallelism, 4);
    const std::string mode = argv[1];
    if (mode != "control" && mode != "distribute-x" && mode != "distribute-y")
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
        if (model.objects.size() < 3 || model.objects.front()->instances.empty() ||
            model.objects.front()->volumes.empty())
            throw std::runtime_error("fixture must contain at least three objects with instances and volumes");
        Json bed_shape;
        const Vec3d target = plate0_center(config, &bed_shape);
        result["bed_shape"] = bed_shape;
        result["plate0_center"] = {target.x(), target.y(), target.z()};
        result["before_action"] = model_json(model);
        if (mode == "distribute-x")
            result["distribute_x"] = distribute_objects(model, 0);
        else if (mode == "distribute-y")
            result["distribute_y"] = distribute_objects(model, 1);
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

        std::cerr << "stage=print.process whole\n";
        result["slices"] = Json::array({slice_whole(stored_model, stored_config, argv[6])});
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
