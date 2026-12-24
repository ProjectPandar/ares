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
#include <vector>

using namespace Slic3r;
using Json = nlohmann::json;

#include "drop_common.hpp"

static Json drop_object(ModelObject &object)
{
    const BoundingBoxf3 before = object_world_bbox(object);
    double min_z = DBL_MAX;
    for (size_t i = 0; i < object.instances.size(); ++i)
        min_z = std::min(min_z, object.get_instance_min_z(i));
    if (min_z == DBL_MAX)
        min_z = 0.0;
    const bool can_drop = std::abs(min_z) > 0.001;
    Vec3d displacement(0.0, 0.0, 0.0);
    if (can_drop)
        displacement = Vec3d(0.0, 0.0, -min_z);
    object.translate_instances(displacement);
    const BoundingBoxf3 after = object_world_bbox(object);
    return {{"before", bbox_json(before)},
            {"min_z", min_z},
            {"can_drop", can_drop},
            {"displacement", {displacement.x(), displacement.y(), displacement.z()}},
            {"after", bbox_json(after)}};
}

// GLCanvas3D::do_move's scene-wide Auto-Drop grounding loop (GLCanvas3D.cpp:5762-5777).
static void ground_auto_drop(Model &model)
{
    for (ModelObject *object : model.objects) {
        if (!object->auto_drop)
            continue;
        for (size_t i = 0; i < object->instances.size(); ++i) {
            const double shift_z = object->get_instance_min_z(i);
            if (shift_z > SINKING_Z_THRESHOLD && shift_z != 0.0f)
                object->translate_instance(i, Vec3d(0.0, 0.0, -shift_z));
        }
    }
}

// Multi-object instance-mode Selection::drop (Selection.cpp:575-595) followed by
// GLCanvas3D::do_move's per-instance Auto-Drop grounding (GLCanvas3D.cpp:5768-5774).
static Json drop_multi(Model &model)
{
    BoundingBoxf3 before;
    for (const ModelObject *object : model.objects)
        before.merge(object_world_bbox(*object));
    double min_z = DBL_MAX;
    for (const ModelObject *object : model.objects)
        for (size_t i = 0; i < object->instances.size(); ++i)
            min_z = std::min(min_z, object->get_instance_min_z(i));
    if (min_z == DBL_MAX)
        min_z = 0.0;
    const bool can_drop = std::abs(min_z) > -SINKING_Z_THRESHOLD;
    Vec3d displacement(0.0, 0.0, 0.0);
    if (can_drop) {
        displacement = Vec3d(0.0, 0.0, -min_z);
        for (ModelObject *object : model.objects)
            object->translate_instances(displacement);
        ground_auto_drop(model);
    }
    BoundingBoxf3 after;
    for (const ModelObject *object : model.objects)
        after.merge(object_world_bbox(*object));
    return {{"before", bbox_json(before)},
            {"min_z", min_z},
            {"can_drop", can_drop},
            {"displacement", {displacement.x(), displacement.y(), displacement.z()}},
            {"after", bbox_json(after)}};
}

// One selected instance of the first object: Selection::drop instance mode
// (Selection.cpp:553-595) synchronizes the unselected instances' Z
// (Selection.cpp:3085-3088), then do_move grounds every Auto-Drop instance
// in the scene (GLCanvas3D.cpp:5762-5777).
static Json drop_instance(Model &model)
{
    ModelObject &object = *model.objects.front();
    const BoundingBoxf3 before = object_world_bbox(object);
    double min_z = object.get_instance_min_z(0);
    if (min_z == DBL_MAX)
        min_z = 0.0;
    const bool can_drop = std::abs(min_z) > -SINKING_Z_THRESHOLD;
    Vec3d displacement(0.0, 0.0, 0.0);
    if (can_drop) {
        displacement = Vec3d(0.0, 0.0, -min_z);
        object.translate_instance(0, displacement);
        const double synchronized_z = object.instances[0]->get_offset(Z);
        for (size_t i = 1; i < object.instances.size(); ++i) {
            Vec3d offset = object.instances[i]->get_offset();
            offset.z() = synchronized_z;
            object.instances[i]->set_offset(offset);
            object.invalidate_bounding_box();
        }
        ground_auto_drop(model);
    }
    const BoundingBoxf3 after = object_world_bbox(object);
    return {{"before", bbox_json(before)},
            {"min_z", min_z},
            {"can_drop", can_drop},
            {"displacement", {displacement.x(), displacement.y(), displacement.z()}},
            {"after", bbox_json(after)}};
}

// One whole selected object: Selection::drop instance mode over object 0's
// instances, with the scene-wide do_move Auto-Drop loop grounding every
// other floating Auto-Drop object as well (GLCanvas3D.cpp:5762-5777).
static Json drop_one(Model &model)
{
    ModelObject &selected = *model.objects.front();
    BoundingBoxf3 before;
    for (const ModelObject *object : model.objects)
        before.merge(object_world_bbox(*object));
    double min_z = DBL_MAX;
    for (size_t i = 0; i < selected.instances.size(); ++i)
        min_z = std::min(min_z, selected.get_instance_min_z(i));
    if (min_z == DBL_MAX)
        min_z = 0.0;
    const bool can_drop = std::abs(min_z) > -SINKING_Z_THRESHOLD;
    Vec3d displacement(0.0, 0.0, 0.0);
    if (can_drop) {
        displacement = Vec3d(0.0, 0.0, -min_z);
        selected.translate_instances(displacement);
        ground_auto_drop(model);
    }
    BoundingBoxf3 after;
    for (const ModelObject *object : model.objects)
        after.merge(object_world_bbox(*object));
    return {{"before", bbox_json(before)},
            {"min_z", min_z},
            {"can_drop", can_drop},
            {"displacement", {displacement.x(), displacement.y(), displacement.z()}},
            {"after", bbox_json(after)}};
}

// Selected modifier volume (volume 1) of object 0 in instance 0:
// Selection::drop volume mode translates the selected volume by the shared
// (0, 0, -min_z) in world space, then do_move grounds every Auto-Drop
// instance of the scene, including every instance of the multi-instance
// object (GLCanvas3D.cpp:5762-5777).
static Json drop_part(Model &model)
{
    ModelObject &object = *model.objects.front();
    ModelVolume &volume = *object.volumes.at(1);
    const BoundingBoxf3 before = object_world_bbox(object);
    const BoundingBoxf3 volume_before =
        volume.mesh().transformed_bounding_box(object.instances[0]->get_matrix() * volume.get_matrix());
    double min_z = volume_before.min.z();
    const bool can_drop = std::abs(min_z) > -SINKING_Z_THRESHOLD;
    Vec3d displacement(0.0, 0.0, 0.0);
    if (can_drop) {
        displacement = Vec3d(0.0, 0.0, -min_z);
        const Vec3d local = object.instances[0]->get_matrix_no_offset().linear().inverse() * displacement;
        volume.translate(local);
        ground_auto_drop(model);
    }
    const BoundingBoxf3 after = object_world_bbox(object);
    const BoundingBoxf3 volume_after =
        volume.mesh().transformed_bounding_box(object.instances[0]->get_matrix() * volume.get_matrix());
    return {{"before", bbox_json(before)},
            {"min_z", min_z},
            {"can_drop", can_drop},
            {"displacement", {displacement.x(), displacement.y(), displacement.z()}},
            {"after", bbox_json(after)},
            {"volume_after", bbox_json(volume_after)}};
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
        std::cerr << "usage: drop-actions control|drop|drop-multi|drop-instance|drop-one|drop-part input.3mf resources data-dir output.3mf output.gcode output.json\n";
        return 2;
    }
    const tbb::global_control lanes(tbb::global_control::max_allowed_parallelism, 4);
    const std::string mode = argv[1];
    if (mode != "control" && mode != "drop" && mode != "drop-multi" && mode != "drop-instance" &&
        mode != "drop-one" && mode != "drop-part")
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
            throw std::runtime_error("fixture must contain an object with instances and volumes");
        Json bed_shape;
        const Vec3d target = plate0_center(config, &bed_shape);
        result["bed_shape"] = bed_shape;
        result["plate0_center"] = {target.x(), target.y(), target.z()};
        result["before_action"] = model_json(model);
        if (mode == "drop")
            result["drop"] = drop_object(*model.objects.front());
        else if (mode == "drop-multi")
            result["drop"] = drop_multi(model);
        else if (mode == "drop-instance")
            result["drop"] = drop_instance(model);
        else if (mode == "drop-one")
            result["drop"] = drop_one(model);
        else if (mode == "drop-part")
            result["drop"] = drop_part(model);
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
