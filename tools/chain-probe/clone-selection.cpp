#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"
#include "libslic3r/BuildVolume.hpp"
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
#include <algorithm>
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
    Json printable = Json::array();
    for (const ModelInstance *instance : object.instances) {
        instances.push_back(matrix_json(instance->get_matrix()));
        printable.push_back(instance->printable);
    }
    return {{"name", object.name}, {"auto_drop", object.auto_drop}, {"printable", printable}, {"volumes", volumes}, {"instances", instances},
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

// Reproduces the model-data half of the object menu's Clone item
// (GUI_Factories.cpp:2375-2385 -> Plater::clone_selection,
// Plater.cpp:22529-22535 -> CloneDialog.cpp:85-125):
// Selection::copy_to_clipboard (Selection.cpp:2113-2162) snapshots the
// selected object (name, input file, object config, SLA/brim points,
// layer ranges, layer height profile, origin translation; all of its
// instances via add_instance(*src); all of its volumes via
// add_volume(*src) of the first selected instance), leaving
// module_name/printable/auto_drop/cut state at fresh-object defaults.
// Each paste is Model::add_object(*snapshot) (Model.cpp:649-670:
// ModelObject::new_clone, assign_copy Model.cpp:1267-1305 then
// assign_new_unique_ids_recursive Model.cpp:1346-1354, extruder:=1
// patch), names verbatim. Placement replicates
// Selection::paste_objects_from_clipboard single-object arm
// (Selection.cpp:3324-3349) with GLCanvas3D::get_nearest_empty_cell /
// get_empty_cells (GLCanvas3D.cpp:6240-6304) over the plate-0 build
// volume (the printable-area bbox of get_bed_shape, as above):
// every instance of the clone takes the one displacement offset and
// its assemble transformation is reset to its transformation.
// Snapshot/selection/notification work is GUI-only and skipped.
struct BedBox {
    // PartPlate::get_build_volume (PartPlate.cpp:5255-5273): m_bounding_box + SceneEpsilon.
    double min_x, min_y, max_x, max_y, height;
    // PartPlate::m_bounding_box before the SceneEpsilon expansion.
    double shape_min_x, shape_min_y, shape_max_x, shape_max_y;
};

static BedBox bed_box(DynamicPrintConfig &config)
{
    const Points bed = get_bed_shape(config);
    if (bed.empty())
        throw std::runtime_error("project config has no printable_area");
    BedBox box{};
    box.shape_min_x = box.shape_max_x = unscale<double>(bed.front().x());
    box.shape_min_y = box.shape_max_y = unscale<double>(bed.front().y());
    for (const auto &point : bed) {
        box.shape_min_x = std::min(box.shape_min_x, unscale<double>(point.x()));
        box.shape_max_x = std::max(box.shape_max_x, unscale<double>(point.x()));
        box.shape_min_y = std::min(box.shape_min_y, unscale<double>(point.y()));
        box.shape_max_y = std::max(box.shape_max_y, unscale<double>(point.y()));
    }
    box.min_x = box.shape_min_x - BuildVolume::SceneEpsilon;
    box.min_y = box.shape_min_y - BuildVolume::SceneEpsilon;
    box.max_x = box.shape_max_x + BuildVolume::SceneEpsilon;
    box.max_y = box.shape_max_y + BuildVolume::SceneEpsilon;
    if (const auto *opt = config.option<ConfigOptionFloat>("printable_height", true))
        box.height = opt->value;
    return box;
}

// PartPlate::intersects (PartPlate.cpp:5317-5328): BedEpsilon in X/Y, open below.
static bool intersects_bed(const BoundingBoxf3 &bbox, const BedBox &bed)
{
    BoundingBoxf3 print_volume(Vec3d(bed.shape_min_x, bed.shape_min_y, 0.0),
                               Vec3d(bed.shape_max_x, bed.shape_max_y, 1e3));
    print_volume.min(2) = -1e10;
    print_volume.min(0) -= BuildVolume::BedEpsilon;
    print_volume.min(1) -= BuildVolume::BedEpsilon;
    print_volume.max(0) += BuildVolume::BedEpsilon;
    print_volume.max(1) += BuildVolume::BedEpsilon;
    return print_volume.intersects(bbox);
}

// GLCanvas3D::get_empty_cells (GLCanvas3D.cpp:6240-6293) over the
// plate-0 build volume, with m_model replaced by the probe model.
static std::vector<Vec2f> probe_empty_cells(const Model &model, const BedBox &bed,
                                            const Vec2f &start_point, const Vec2f &step)
{
    std::vector<Vec2f> cells;
    std::vector<Vec2f> cells_ret;
    // Keep the upstream types: (float - double) / float casts to int from double,
    // and the loop limit is double - float / 2 against a float.
    const float min_x = start_point.x() - step(0) * int((start_point.x() - bed.min_x) / step(0));
    const float min_y = start_point.y() - step(1) * int((start_point.y() - bed.min_y) / step(1));
    for (float x = min_x; x < bed.max_x - step(0) / 2; x += step(0))
        for (float y = min_y; y < bed.max_y - step(1) / 2; y += step(1))
            cells.emplace_back(x, y);
    for (const ModelObject *model_object : model.objects) {
        if (model_object->instances.empty())
            continue;
        const ModelInstance *model_instance0 = model_object->instances.front();
        Polygon hull_2d = model_object->convex_hull_2d(Geometry::assemble_transform(
            {0.0, 0.0, model_instance0->get_offset().z()}, model_instance0->get_rotation(),
            model_instance0->get_scaling_factor(), model_instance0->get_mirror()));
        if (hull_2d.empty())
            continue;
        const double rotation_z0 = model_object->instances.front()->get_rotation().z();
        for (const ModelInstance *instance : model_object->instances) {
            Geometry::Transformation transformation;
            const Vec3d &offset = instance->get_offset();
            transformation.set_offset({scale_(offset.x()), scale_(offset.y()), 0.0});
            transformation.set_rotation(Z, instance->get_rotation().z() - rotation_z0);
            const Transform3d &trafo = transformation.get_matrix();
            Polygon inst_hull_2d = hull_2d.transform(trafo);
            for (const Vec2f &cell : cells) {
                if (!inst_hull_2d.contains(Point(scale_(cell.x()), scale_(cell.y()))))
                    cells_ret.push_back(cell);
            }
        }
    }
    Vec2f start = start_point;
    if (start_point(0) < 0 && start_point(1) < 0) {
        start(0) = float((bed.min_x + bed.max_x) * 0.5);
        start(1) = float((bed.min_y + bed.max_y) * 0.5);
    }
    std::sort(cells_ret.begin(), cells_ret.end(),
              [start](const Vec2f &cell1, const Vec2f &cell2) { return (cell1 - start).norm() < (cell2 - start).norm(); });
    return cells_ret;
}

static Vec2f probe_nearest_empty_cell(const Model &model, const BedBox &bed,
                                      const Vec2f &start_point, const Vec2f &step)
{
    std::vector<Vec2f> empty_cells = probe_empty_cells(model, bed, start_point, step);
    if (!empty_cells.empty())
        return empty_cells.front();
    const double offset =
        0.05 * std::max(bed.shape_max_x - bed.shape_min_x, bed.shape_max_y - bed.shape_min_y);
    return {float(start_point(0) + offset), float(start_point(1) + offset)};
}

static Json apply_action(Model &model, const std::string &mode, DynamicPrintConfig &config)
{
    int count = 0;
    bool group = false;
    bool delete_source = false;
    bool cut_all = false;
    if (mode == "clone1") {
        count = 1;
    } else if (mode == "clone2") {
        count = 2;
    } else if (mode == "group1") {
        count = 1;
        group = true;
    } else if (mode == "group2") {
        count = 2;
        group = true;
    } else if (mode == "paste_after_delete") {
        count = 1;
        delete_source = true;
    } else if (mode == "paste_after_cut") {
        count = 1;
        group = true;
        cut_all = true;
    } else {
        throw std::runtime_error("unknown mode " + mode);
    }

    // Stage 1: clipboard snapshot (Selection.cpp:2113-2162), whole-object items:
    // every instance and every volume of the first selected instance.
    Model clipboard;
    std::vector<const ModelObject *> sources;
    if (group) {
        for (const ModelObject *object : model.objects)
            sources.push_back(object);
    } else {
        sources.push_back(model.objects.front());
    }
    for (const ModelObject *src : sources) {
        ModelObject *clip = clipboard.add_object();
        clip->name                 = src->name;
        clip->input_file           = src->input_file;
        clip->config.assign_config(src->config);
        clip->sla_support_points   = src->sla_support_points;
        clip->sla_points_status    = src->sla_points_status;
        clip->sla_drain_holes      = src->sla_drain_holes;
        clip->brim_points          = src->brim_points;
        clip->layer_config_ranges  = src->layer_config_ranges;
        clip->layer_height_profile.assign(src->layer_height_profile);
        clip->origin_translation   = src->origin_translation;
        for (ModelInstance *instance : src->instances)
            clip->add_instance(*instance);
        for (ModelVolume *volume : src->volumes) {
            ModelVolume *dst_volume = clip->add_volume(*volume);
            dst_volume->set_new_unique_id();
        }
    }

    // Cut/delete after the snapshot, before paste placement searches the live model.
    if (delete_source)
        model.delete_object(size_t(0));
    if (cut_all)
        while (!model.objects.empty())
            model.delete_object(size_t(0));

    const BedBox bed = bed_box(config);
    Json displacements = Json::array();
    for (int paste = 0; paste < count; ++paste) {
        // Stage 2: one paste (Selection.cpp:3293-3362), single-object or group arm.
        const ModelObjectPtrs &src_objects = clipboard.objects;
        Vec2d shift_all = {0, 0};
        Vec2f empty_cell_all = {0, 0};
        if (src_objects.size() > 1) {
            BoundingBoxf3 bbox_all;
            for (const ModelObject *src_object : src_objects) {
                BoundingBoxf3 bbox = src_object->instance_convex_hull_bounding_box(size_t(0));
                bbox_all.merge(bbox);
            }
            auto bsize = bbox_all.size();
            if (bsize.x() < bsize.y())
                shift_all = {bbox_all.size().x(), 0};
            else
                shift_all = {0, bbox_all.size().y()};
        }
        for (size_t i = 0; i < src_objects.size(); i++) {
            const ModelObject *src_object = src_objects[i];
            ModelObject *dst_object = model.add_object(*src_object);
            const BoundingBoxf3 bbox = src_object->instance_convex_hull_bounding_box(size_t(0));
            const bool in_current = intersects_bed(bbox, bed);
            const Vec3d center((bed.min_x + bed.max_x) * 0.5, (bed.min_y + bed.max_y) * 0.5,
                               bed.height * 0.5);
            const Vec3d start_point = in_current ? bbox.center() : center;
            const Vec3d start_offset = in_current ? src_object->instances.front()->get_offset() : center;
            Vec3d displacement;
            if (shift_all(0) != 0 || shift_all(1) != 0) {
                if (i == 0)
                    empty_cell_all = probe_nearest_empty_cell(
                        model, bed, {float(start_point.x()), float(start_point.y())},
                        {float(bbox.size().x() + 1), float(bbox.size().y() + 1)});
                const Vec3d instance_shift = src_object->instances.front()->get_offset() -
                                             src_objects[0]->instances.front()->get_offset();
                displacement = {shift_all.x() + empty_cell_all.x() + instance_shift.x(),
                                shift_all.y() + empty_cell_all.y() + instance_shift.y(), start_offset.z()};
            } else {
                const Vec3d point_offset = start_offset - start_point;
                const Vec2f empty_cell = probe_nearest_empty_cell(
                    model, bed, {float(start_point.x()), float(start_point.y())},
                    {float(bbox.size().x() + 1), float(bbox.size().y() + 1)});
                displacement = {empty_cell.x() + point_offset.x(), empty_cell.y() + point_offset.y(),
                                start_offset.z()};
            }
            for (ModelInstance *inst : dst_object->instances) {
                inst->set_offset(displacement);
                Geometry::Transformation trafo = inst->get_transformation();
                inst->set_assemble_transformation(trafo);
            }
            displacements.push_back({displacement.x(), displacement.y(), displacement.z()});
        }
    }
    return {{"count", count}, {"displacements", displacements}};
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
        return {{"label", "whole"}, {"empty", true}, {"bytes", 0}, {"sha1", sha1_bytes(gcode)}};
    return {{"label", "whole"}, {"path", gcode_path}, {"bytes", gcode.size()},
            {"sha1", sha1_bytes(gcode)}};
}

int main(int argc, char **argv)
{
    if (argc != 8) {
        std::cerr << "usage: clone-selection-actions control|clone1|clone2|group1|group2|paste_after_delete|paste_after_cut input.3mf resources data-dir output.3mf output.gcode output.json\n";
        return 2;
    }
    const tbb::global_control lanes(tbb::global_control::max_allowed_parallelism, 4);
    const std::string mode = argv[1];
    static const char *modes[] = {"control", "clone1", "clone2", "group1", "group2", "paste_after_delete",
                                   "paste_after_cut"};
    bool known_mode = false;
    for (const char *candidate : modes)
        known_mode = known_mode || mode == candidate;
    if (!known_mode)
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
        if (model.objects.empty())
            throw std::runtime_error("fixture must contain an object with instances and volumes");
        for (const ModelObject *object : model.objects)
            if (object->instances.empty() || object->volumes.empty())
                throw std::runtime_error("fixture must contain an object with instances and volumes");
        Json bed_shape;
        const Vec3d target = plate0_center(config, &bed_shape);
        result["bed_shape"] = bed_shape;
        result["plate0_center"] = {target.x(), target.y(), target.z()};
        result["before_action"] = model_json(model);
        if (mode != "control")
            result["action"] = apply_action(model, mode, config);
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
        try {
            result["slices"] = Json::array({slice_whole(stored_model, stored_config, argv[6])});
        } catch (const std::exception &slice_error) {
            // Floating or fully unprintable results cannot be sliced;
            // the receipt records that instead of failing the probe.
            Json entry;
            entry["label"] = "whole";
            entry["error"] = slice_error.what();
            result["slices"] = Json::array({entry});
        }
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
