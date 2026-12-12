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

// "Align top-bottom center" (CENTER_Z, GUI_Factories.cpp:2458): align_objects
// (:57-76, case :66) -> align_to_center (:136-228) objects branch (:207-228):
// every instance moves by selection center z minus own center z, unconditionally.
// "Distribute top-bottom" (DISTRIBUTE_Z, :2447): distribute_objects (:78-94,
// case :89) -> distribute_z (:267-274) -> distribute_objects_generic (:447-531)
// objects branch (:498-531): interior entries only, |offset| > 1e-6. Both write
// back via translate_instance (Model.cpp:1930-1935).
// The is_z Auto-Drop condition (get_items_count :737-738, :749-750) refuses either
// while any selected object has auto_drop on (fixture carries "0"). With it off,
// do_move's drop (GLCanvas3D.cpp:5768, same flag) cannot re-ground the result.
static void require_auto_drop_off(const Model &model, const char *what)
{
    for (const ModelObject *object : model.objects)
        if (object->auto_drop)
            throw std::runtime_error(std::string("refused: auto_drop on for ") + what);
}

static Json align_center_z(Model &model)
{
    require_auto_drop_off(model, "CENTER_Z");
    const BoundingBoxf3 before = selection_world_bbox(model);
    struct Entry { size_t object; size_t instance; BoundingBoxf3 bbox; double disp_z; };
    std::vector<Entry> entries;
    for (size_t o = 0; o < model.objects.size(); ++o)
        for (size_t i = 0; i < model.objects[o]->instances.size(); ++i) {
            BoundingBoxf3 bb = instance_world_bbox(*model.objects[o], i);
            entries.push_back({o, i, bb, 0.0});
        }
    if (entries.size() < 2)
        throw std::runtime_error("can_align refused: CENTER_Z requires at least two selected instances");
    const double reference = before.center().z();
    Json list = Json::array();
    for (auto &e : entries) {
        e.disp_z = reference - e.bbox.center().z();
        list.push_back({{"object", e.object}, {"instance", e.instance},
                        {"bbox_min_z", e.bbox.min.z()}, {"bbox_max_z", e.bbox.max.z()}, {"bbox_center_z", e.bbox.center().z()},
                        {"auto_drop", model.objects[e.object]->auto_drop},
                        {"displacement", {0.0, 0.0, e.disp_z}}, {"before", bbox_json(e.bbox)}});
        model.objects[e.object]->translate_instance(e.instance, Vec3d(0.0, 0.0, e.disp_z));
    }
    return {{"align", "CENTER_Z"}, {"entries", list}, {"before", bbox_json(before)},
            {"after", bbox_json(selection_world_bbox(model))},
            {"objects_selected", model.objects.size()}, {"selection_center_z", reference}};
}

static Json distribute_z(Model &model)
{
    require_auto_drop_off(model, "DISTRIBUTE_Z");
    const BoundingBoxf3 before = selection_world_bbox(model);
    struct Entry { size_t object; size_t instance; BoundingBoxf3 bbox; double coord; double disp_z; };
    std::vector<Entry> entries;
    for (size_t o = 0; o < model.objects.size(); ++o)
        for (size_t i = 0; i < model.objects[o]->instances.size(); ++i) {
            BoundingBoxf3 bb = instance_world_bbox(*model.objects[o], i);
            entries.push_back({o, i, bb, bb.center().z(), 0.0});
        }
    if (entries.size() < 3)
        throw std::runtime_error("can_distribute refused: DISTRIBUTE_Z requires at least three selected instances");
    std::vector<Entry> sorted = entries;
    std::sort(sorted.begin(), sorted.end(), [](const Entry& a, const Entry& b) { return a.coord < b.coord; });
    const double min_coord = sorted.front().coord, max_coord = sorted.back().coord;
    const double interval = (max_coord - min_coord) / static_cast<double>(sorted.size() - 1);
    Json list = Json::array();
    for (size_t idx = 0; idx < sorted.size(); ++idx) {
        auto &e = sorted[idx];
        double target = e.coord;
        if (idx >= 1 && idx < sorted.size() - 1) {
            target = min_coord + static_cast<double>(idx) * interval;
            e.disp_z = target - e.coord;
            if (std::abs(e.disp_z) > 1e-6)
                model.objects[e.object]->translate_instance(e.instance, Vec3d(0.0, 0.0, e.disp_z));
            else
                e.disp_z = 0.0;
        }
        list.push_back({{"object", e.object}, {"instance", e.instance}, {"sorted_index", idx},
                        {"bbox_min_z", e.bbox.min.z()}, {"bbox_max_z", e.bbox.max.z()}, {"bbox_center_z", e.bbox.center().z()}, {"target_coord_z", target},
                        {"auto_drop", model.objects[e.object]->auto_drop},
                        {"displacement", {0.0, 0.0, e.disp_z}}, {"before", bbox_json(e.bbox)}});
    }
    return {{"distribute", "DISTRIBUTE_Z"}, {"entries_sorted", list}, {"before", bbox_json(before)},
            {"after", bbox_json(selection_world_bbox(model))}, {"objects_selected", model.objects.size()},
            {"min_center_z", min_coord}, {"max_center_z", max_coord}, {"interval", interval}};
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
        std::cerr << "usage: align-centerz-distributez-actions control|align-center-z|distribute-z input.3mf resources data-dir output.3mf output.gcode output.json\n";
        return 2;
    }
    const tbb::global_control lanes(tbb::global_control::max_allowed_parallelism, 4);
    const std::string mode = argv[1];
    if (mode != "control" && mode != "align-center-z" && mode != "distribute-z")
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
        if (mode == "align-center-z")
            result["align_center_z"] = align_center_z(model);
        else if (mode == "distribute-z")
            result["distribute_z"] = distribute_z(model);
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
