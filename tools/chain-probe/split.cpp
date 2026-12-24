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
            {"auto_drop", object.auto_drop}, {"bed_z_min", object.min_z()}, {"bed_z_max", object.max_z()}};
}

static void store_project(const char *path, Model &model, DynamicPrintConfig &config)
{
    PlateData plate;
    plate.plate_index = 0;
    for (int object = 0; object < static_cast<int>(model.objects.size()); ++object)
        for (int instance = 0; instance < static_cast<int>(model.objects[object]->instances.size()); ++instance)
            plate.objects_and_instances.emplace_back(object, instance);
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

static void split_objects(Model &model, bool remap_paint, bool auto_drop)
{
    // Plater.cpp:10992-10999 clones the model, calls ModelObject::split, and replaces the source object.
    Model split_model = model;
    ModelObject *current = split_model.objects.front();
    ModelObjectPtrs new_objects;
    // Model.cpp:2286-2300 assigns split-object names and copies object plus volume config.
    // Model.cpp:2304-2307 copies instances and creates each resulting volume.
    // Model.cpp:2322-2343 clears volume config, applies instance offset and assembly transforms,
    // and resets the source before returning each object.
    current->split(&new_objects, remap_paint);

    // Plater.cpp:11002-11035: one result only warns and leaves the source; zero results
    // enter the else branch, remove the source and load no result objects.
    if (new_objects.size() == 1)
        return;
    model.delete_object(size_t(0));
    for (const ModelObject *object : new_objects) {
        ModelObject *added = model.add_object(*object);
        if (!auto_drop) {
            // Plater.cpp:10382-10388: set auto_drop=false and lift only below-bed results.
            added->auto_drop = false;
            const double dist_to_bed = std::min(added->min_z(), 0.0);
            added->translate_instances(Vec3d(0.0, 0.0, -dist_to_bed));
        } else {
            // Plater.cpp:10389-10391: ensure_on_bed(false), which skips auto_drop=false objects.
            added->ensure_on_bed(false);
        }
    }

    // Plater.cpp:11037-11043 updates printable state and selection. Those operations are
    // GUI-only and do not change Model, archive, or Print data, so they are skipped.
}

static void split_parts(Model &model, unsigned int filament_count, bool remap_paint)
{
    // GUI_ObjectList.cpp:3082-3100 checks the selected volume and calls ModelVolume::split.
    ModelObject *object = model.objects.front();
    ModelVolume *volume = object->volumes.front();
    for (ModelVolume *candidate : object->volumes)
        if (!candidate->is_model_part()) {
            volume = candidate;
            break;
        }
    if (!volume->is_splittable())
        throw std::runtime_error("fixture volume is not splittable");
    // Model.cpp:2962-3027 splits the volume, assigns names and extruder config, resets
    // source metadata, and translates each new volume by the original offset.
    volume->split(filament_count, remap_paint);
    // GUI_ObjectList.cpp:3101-3117 rebuilds only the tree children and settings rows.
    // GUI_ObjectList.cpp:3119-3128 clears input_file and sends GUI notifications. The
    // input_file mutation is model data and is preserved here. Tree, cursor, snapshot,
    // expansion, and notification work is GUI-only and is skipped.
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

static Json slice_isolated(const ModelObject &source_object,
                           const DynamicPrintConfig &config, const std::string &path,
                           const std::string &label)
{
    // Native slices the installed result through Print. Recreate one result volume in a
    // fresh Model so this receipt exercises the normal Print path without retaining the
    // temporary ModelObject clone used by ModelObject::split.
    Model isolated;
    ModelObject *object = isolated.add_object();
    object->name = source_object.name;
    object->auto_drop = source_object.auto_drop;
    object->config.assign_config(source_object.config);
    for (const ModelInstance *instance : source_object.instances)
        object->add_instance(*instance);
    for (const ModelVolume *volume : source_object.volumes)
        object->add_volume(*volume);
    object->ensure_on_bed(false);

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
    print.auto_assign_extruders(object);
    print.apply(isolated, print_config);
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
    return {{"label", label}, {"path", gcode_path}, {"bytes", gcode.size()},
            {"sha1", sha1_bytes(gcode)}};
}

int main(int argc, char **argv)
{
    if (argc != 8) {
        std::cerr << "usage: split mode input.3mf resources data-dir output.3mf output.gcode output.json\n";
        return 2;
    }
    const tbb::global_control lanes(tbb::global_control::max_allowed_parallelism, 4);
    const std::string mode = argv[1];
    if (mode != "objects" && mode != "objects-keep-z" && mode != "parts")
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
        if (config.empty() || model.objects.size() != 1 || model.objects.front()->instances.empty() ||
            model.objects.front()->volumes.empty())
            throw std::runtime_error("fixture must contain one object with instances and volumes");
        const bool remap_paint = false;
        if (mode == "objects")
            split_objects(model, remap_paint, true);
        else if (mode == "objects-keep-z")
            split_objects(model, remap_paint, false);
        else {
            const auto *colors = config.option<ConfigOptionStrings>("filament_colour", false);
            const unsigned int filament_count = colors == nullptr ? 1U : static_cast<unsigned int>(colors->values.size());
            split_parts(model, filament_count, remap_paint);
        }
        config.set_key_value("enable_prime_tower", new ConfigOptionBool(false));
        result["version"] = version.to_string();
        result["source_origin"] = static_cast<int>(origin);
        result["after_split"] = model_json(model);
        store_project(argv[5], model, config);
        result["stored_sha1"] = sha1_bytes(read_bytes(argv[5]));

        DynamicPrintConfig stored_config;
        En3mfType stored_origin = En3mfType::From_Other;
        Semver stored_version;
        std::cerr << "stage=reopen.begin\n";
        Model stored_model = load_model(argv[5], stored_config, stored_origin, stored_version);
        std::cerr << "stage=reopen.done\n";
        result["reopened"] = model_json(stored_model);

        result["slices"] = Json::array();
        size_t slice_index = 0;
        for (size_t object_index = 0; object_index < stored_model.objects.size(); ++object_index) {
            const ModelObject &object = *stored_model.objects[object_index];
            const std::string path = slice_index == 0
                ? argv[6]
                : std::string(argv[6]) + "." + std::to_string(slice_index);
            const std::string label = mode + ".object-" + std::to_string(object_index);
            std::cerr << "stage=print.process " << label << '\n';
            try {
                result["slices"].push_back(slice_isolated(object, stored_config, path, label));
            } catch (const std::exception &error) {
                result["slices"].push_back({{"label", label}, {"error", error.what()}});
            }
            ++slice_index;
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
