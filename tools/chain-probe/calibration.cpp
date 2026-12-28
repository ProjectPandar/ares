#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"
#include "libslic3r/Format/bbs_3mf.hpp"
#include "libslic3r/Format/DRC.hpp"
#include "libslic3r/Format/STL.hpp"
#include "libslic3r/CutUtils.hpp"
#include "libslic3r/Geometry.hpp"
#include "libslic3r/Point.hpp"
#include "libslic3r/TriangleMesh.hpp"
#include "libslic3r/GCode/GCodeProcessor.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/Preset.hpp"
#include "libslic3r/Print.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "libslic3r/Utils.hpp"
#include "libslic3r/calib.hpp"
#include <nlohmann/json.hpp>
#include <tbb/global_control.h>
#include <fstream>
#include <iostream>
#include <iterator>
#include <stdexcept>
#include <string>

using namespace Slic3r;
using Json = nlohmann::json;

static std::string read_bytes(const char *path)
{
    std::ifstream stream(path, std::ios::binary);
    if (!stream)
        throw std::runtime_error(std::string("cannot open ") + path);
    return {std::istreambuf_iterator<char>(stream), std::istreambuf_iterator<char>()};
}

static Model load_model(const char *path, DynamicPrintConfig &config)
{
    ConfigSubstitutionContext substitutions{ForwardCompatibilitySubstitutionRule::Enable};
    PlateDataPtrs plates;
    std::vector<Preset *> presets;
    En3mfType origin = En3mfType::From_Other;
    Semver version;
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

// --- Temperature preparation probe (Plater::calib_temp headless mirror) ---
static Json json_vec3(const Vec3d &v)
{
    return Json::array({v.x(), v.y(), v.z()});
}

static Json json_bbox(const double mn[3], const double mx[3])
{
    return Json::array({mn[0], mn[1], mn[2], mx[0], mx[1], mx[2]});
}

static Json geometry_json(const Model &model)
{
    Json objects = Json::array();
    for (const ModelObject *object : model.objects) {
        Json entry = {{"name", object->name}, {"instances", object->instances.size()}};
        if (!object->instances.empty()) {
            const ModelInstance *instance = object->instances.front();
            entry["offset"] = json_vec3(instance->get_offset());
            entry["rotation"] = json_vec3(instance->get_rotation());
            entry["scaling"] = json_vec3(instance->get_scaling_factor());
            if (!object->volumes.empty()) {
                entry["volume_offset"] = json_vec3(object->volumes.front()->get_offset());
                entry["volume_scaling"] = json_vec3(object->volumes.front()->get_scaling_factor());
            }
        }
        double mn[3] = {1e300, 1e300, 1e300};
        double mx[3] = {-1e300, -1e300, -1e300};
        double area = 0.0, volume = 0.0;
        size_t triangles = 0, vertices = 0;
        if (!object->instances.empty()) {
            const Transform3d instance_matrix = object->instances.front()->get_matrix();
            for (const ModelVolume *vol : object->volumes) {
                if (!vol->is_model_part())
                    continue;
                const Transform3d matrix = instance_matrix * vol->get_matrix();
                const indexed_triangle_set &its = vol->mesh().its;
                std::vector<Vec3d> world;
                world.reserve(its.vertices.size());
                for (const Vec3f &v : its.vertices) {
                    Vec3d p = matrix * Vec3d(v.x(), v.y(), v.z());
                    world.emplace_back(p);
                    for (int axis = 0; axis < 3; ++axis) {
                        mn[axis] = std::min(mn[axis], p(axis));
                        mx[axis] = std::max(mx[axis], p(axis));
                    }
                }
                vertices += world.size();
                for (const auto &tri : its.indices) {
                    const Vec3d &a = world[tri(0)];
                    const Vec3d &b = world[tri(1)];
                    const Vec3d &c = world[tri(2)];
                    area += 0.5 * (b - a).cross(c - a).norm();
                    volume += a.dot(b.cross(c)) / 6.0;
                    ++triangles;
                }
            }
        }
        entry["bbox"] = json_bbox(mn, mx);
        entry["triangles"] = triangles;
        entry["vertices"] = vertices;
        entry["area"] = area;
        entry["volume"] = std::abs(volume);
        objects.push_back(std::move(entry));
    }
    return objects;
}

static BoundingBoxf bed_extents(const DynamicPrintConfig &config)
{
    const auto *points = config.option<ConfigOptionPoints>("printable_area");
    return points == nullptr ? BoundingBoxf(Vec2d(0.0, 0.0), Vec2d(200.0, 200.0)) : get_extents(points->values);
}

static void place_fresh_object(ModelObject *object, const DynamicPrintConfig &config)
{
    object->center_around_origin();
    ModelInstance *instance = object->add_instance();
    const BoundingBoxf bed = bed_extents(config);
    instance->set_offset(Vec3d(bed.center().x(), bed.center().y(), 0.0));
    object->ensure_on_bed(false);
}

static void cut_horizontal_probe(Model &model, double z, ModelObjectCutAttributes attributes)
{
    ModelObject *object = model.objects.front();
    const Vec3d instance_offset = object->instances.front()->get_offset();
    Cut cut(object, 0, Geometry::translation_transform(z * Vec3d::UnitZ() - instance_offset), attributes);
    const ModelObjectPtrs &cuts = cut.perform_with_plane();
    std::vector<ModelObject *> added;
    for (ModelObject *piece : cuts)
        added.push_back(model.add_object(*piece));
    model.delete_object(static_cast<size_t>(0));
    for (ModelObject *piece : added)
        piece->ensure_on_bed(false);
}

static bool load_drc_model(const std::string &path, Model &model)
{
    return load_drc(path.c_str(), &model) && !model.objects.empty();
}

static Json prepared_config_settings(const DynamicPrintConfig &config)
{
    auto b = [&](const char *key) { return config.option<ConfigOptionBool>(key)->value; };
    auto f = [&](const char *key) { return config.option<ConfigOptionFloat>(key)->value; };
    auto ints = [&](const char *key) {
        Json out = Json::array();
        if (const auto *option = config.option<ConfigOptionInts>(key))
            for (int value : option->values)
                out.push_back(value);
        return out;
    };
    return {
        {"resonance_avoidance", b("resonance_avoidance")},
        {"nozzle_temperature_initial_layer", ints("nozzle_temperature_initial_layer")},
        {"nozzle_temperature", ints("nozzle_temperature")},
        {"enable_wrapping_detection", b("enable_wrapping_detection")},
        {"initial_layer_print_height", f("initial_layer_print_height")},
    };
}

static Json object_config_json(const ModelObject &object)
{
    Json out = Json::object();
    for (const char *key : {"layer_height", "brim_type", "brim_width", "brim_object_gap",
                            "alternate_extra_wall", "seam_slope_type", "overhang_reverse",
                            "precise_z_height", "enable_support", "support_type", "support_style",
                            "support_on_build_plate_only", "support_base_pattern"}) {
        if (object.config.has(key))
            out[key] = object.config.opt_serialize(key);
    }
    return out;
}

static double belt_angle_for_config(const DynamicPrintConfig &config)
{
    const auto *belt = config.option<ConfigOptionBool>("belt_printer");
    if (belt == nullptr || !belt->value)
        return 0.0;
    const auto *axis = config.option<ConfigOptionEnum<BeltRotationAxis>>("belt_slice_rotation");
    const auto *angle = config.option<ConfigOptionFloat>("belt_slice_rotation_angle");
    if (axis == nullptr || angle == nullptr)
        return 0.0;
    if (axis->value != BeltRotationAxis::X && axis->value != BeltRotationAxis::Y)
        return 0.0;
    const double radians = -angle->value * M_PI / 180.0;
    return std::abs(radians) > 1e-4 ? std::abs(radians) : 0.0;
}

static Json prepare_upright(DynamicPrintConfig &config, const std::string &resources,
                            double start, double end, bool resize)
{
    constexpr double base_nozzle = 0.4;
    constexpr double block_height = 10.0;
    constexpr int temp_step = 5;
    Model model;
    if (!load_drc_model(resources + "/calib/temperature_tower/temperature_tower.drc", model))
        throw std::runtime_error("cannot load temperature_tower.drc");
    place_fresh_object(model.objects.front(), config);

    const long start_temp = std::lround(start);
    const auto *nozzles = config.option<ConfigOptionFloats>("nozzle_diameter");
    double nozzle = base_nozzle;
    if (nozzles != nullptr && !nozzles->values.empty()) {
        nozzle = nozzles->values.front();
        if (nozzle <= 0.0)
            nozzle = base_nozzle;
    }
    const double scale = nozzle / base_nozzle;

    auto obj_bb = model.objects.front()->bounding_box_exact();
    long block_count = std::lround((500.0 - end) / temp_step + 1.0);
    if (block_count > 0) {
        const double new_height = block_count * block_height - EPSILON;
        if (new_height < obj_bb.size().z())
            cut_horizontal_probe(model, new_height, ModelObjectCutAttribute::KeepLower);
    }
    obj_bb = model.objects.front()->bounding_box_exact();
    block_count = std::lround((500.0 - start) / temp_step);
    if (block_count > 0) {
        const double new_height = block_count * block_height + EPSILON;
        if (new_height < obj_bb.size().z())
            cut_horizontal_probe(model, new_height, ModelObjectCutAttribute::KeepUpper);
    }
    if (resize && std::abs(scale - 1.0) > EPSILON)
        model.objects.front()->scale(scale, scale, scale);
    model.objects.front()->ensure_on_bed();

    config.set_key_value("resonance_avoidance", new ConfigOptionBool(false));
    if (auto *temps = config.option<ConfigOptionInts>("nozzle_temperature_initial_layer")) {
        for (int &value : temps->values)
            value = static_cast<int>(start_temp);
        config.set_key_value("nozzle_temperature_initial_layer", temps->clone());
    } else
        config.set_key_value("nozzle_temperature_initial_layer", new ConfigOptionInts(1, static_cast<int>(start_temp)));
    if (auto *temps = config.option<ConfigOptionInts>("nozzle_temperature")) {
        for (int &value : temps->values)
            value = static_cast<int>(start_temp);
        config.set_key_value("nozzle_temperature", temps->clone());
    } else
        config.set_key_value("nozzle_temperature", new ConfigOptionInts(1, static_cast<int>(start_temp)));
    if (resize)
        model.objects.front()->config.set_key_value("layer_height", new ConfigOptionFloat(nozzle / 2.0));
    ModelObject *object = model.objects.front();
    object->config.set_key_value("brim_type", new ConfigOptionEnum<BrimType>(btOuterOnly));
    object->config.set_key_value("brim_width", new ConfigOptionFloat(5.0));
    object->config.set_key_value("brim_object_gap", new ConfigOptionFloat(0.0));
    object->config.set_key_value("alternate_extra_wall", new ConfigOptionBool(false));
    object->config.set_key_value("seam_slope_type", new ConfigOptionEnum<SeamScarfType>(SeamScarfType::None));
    object->config.set_key_value("overhang_reverse", new ConfigOptionBool(false));
    object->config.set_key_value("precise_z_height", new ConfigOptionBool(false));
    config.set_key_value("enable_wrapping_detection", new ConfigOptionBool(false));
    if (resize)
        config.set_key_value("initial_layer_print_height", new ConfigOptionFloat(nozzle / 2.0));

    return {
        {"settings", prepared_config_settings(config)},
        {"object_config", object_config_json(*object)},
        {"geometry", geometry_json(model)},
        {"custom_gcodes", Json::array()},
    };
}

static Json prepare_belt_standard(DynamicPrintConfig &config, const std::string &resources,
                                  double start, double end)
{
    constexpr double base_nozzle = 0.4;
    constexpr double block_height = 10.0;
    constexpr int temp_step = 5;
    const long start_temp = std::lround(start);
    const long end_temp = std::lround(end);
    const int n_blocks = std::max(1, static_cast<int>((start_temp - end_temp) / temp_step) + 1);
    const auto *nozzles = config.option<ConfigOptionFloats>("nozzle_diameter");
    double nozzle = base_nozzle;
    if (nozzles != nullptr && !nozzles->values.empty()) {
        nozzle = nozzles->values.front();
        if (nozzle <= 0.0)
            nozzle = base_nozzle;
    }
    const double scale = nozzle / base_nozzle;
    Model model;
    for (int i = 0; i < n_blocks; ++i) {
        const long temp = start_temp - static_cast<long>(i) * temp_step;
        Model block;
        if (!load_drc_model(resources + "/calib/temperature_tower/temperature_tower.drc", block))
            throw std::runtime_error("cannot load temperature_tower.drc");
        place_fresh_object(block.objects.front(), config);
        const double block_bottom = double(std::lround(double(500 - temp) / temp_step)) * block_height;
        auto obj_bb = block.objects.front()->bounding_box_exact();
        if (block_bottom + block_height < obj_bb.size().z()) {
            cut_horizontal_probe(block, block_bottom + block_height - EPSILON, ModelObjectCutAttribute::KeepLower);
        }
        if (block_bottom > 0.0) {
            cut_horizontal_probe(block, block_bottom + EPSILON, ModelObjectCutAttribute::KeepUpper);
        }
        ModelObject *object = block.objects.front();
        if (std::abs(scale - 1.0) > EPSILON)
            object->scale(scale, scale, scale);
        object->name = "temp_" + std::to_string(temp);
        object->config.set_key_value("layer_height", new ConfigOptionFloat(nozzle / 2.0));
        object->config.set_key_value("alternate_extra_wall", new ConfigOptionBool(false));
        object->config.set_key_value("seam_slope_type", new ConfigOptionEnum<SeamScarfType>(SeamScarfType::None));
        object->config.set_key_value("overhang_reverse", new ConfigOptionBool(false));
        object->config.set_key_value("precise_z_height", new ConfigOptionBool(false));
        object->ensure_on_bed();
        model.add_object(*object);
    }
    const double angle = belt_angle_for_config(config);
    const double cot_a = 1.0 / std::max(0.1, std::tan(angle));
    double cursor = 20.0;
    for (ModelObject *object : model.objects) {
        ModelInstance *instance = object->instances.front();
        const BoundingBoxf3 bb = object->instance_bounding_box(0);
        instance->set_offset(Y, instance->get_offset(Y) + (cursor - bb.min.y()));
        object->invalidate_bounding_box();
        cursor += bb.size().y() + bb.size().z() * cot_a + 5.0;
    }
    config.set_key_value("resonance_avoidance", new ConfigOptionBool(false));
    config.set_key_value("nozzle_temperature_initial_layer", new ConfigOptionInts(1, static_cast<int>(start_temp)));
    config.set_key_value("nozzle_temperature", new ConfigOptionInts(1, static_cast<int>(start_temp)));
    config.set_key_value("enable_wrapping_detection", new ConfigOptionBool(false));
    config.set_key_value("initial_layer_print_height", new ConfigOptionFloat(nozzle / 2.0));
    config.set_key_value("skirt_loops", new ConfigOptionInt(0));

    Json objects_config = Json::array();
    for (const ModelObject *object : model.objects)
        objects_config.push_back(object_config_json(*object));
    return {
        {"settings", prepared_config_settings(config)},
        {"object_configs", objects_config},
        {"geometry", geometry_json(model)},
        {"custom_gcodes", Json::array()},
    };
}

static Json prepare_belt_overhang(DynamicPrintConfig &config, const std::string &resources,
                                  double start, double end)
{
    constexpr int temp_step = 5;
    constexpr double pitch_y = 74.718;
    const long t_start = std::lround(start);
    const long t_end = std::lround(end);
    std::vector<long> temps;
    const int step = t_start >= t_end ? -temp_step : temp_step;
    for (long t = t_start; (step < 0) ? (t >= t_end) : (t <= t_end); t += step)
        temps.push_back(t);
    if (temps.empty())
        temps.push_back(t_start);
    const std::string asset = resources + "/calib/temperature_tower/belt_temp_tower_" +
        std::to_string(t_start) + "_" + std::to_string(t_end) + ".stl";
    Model model;
    if (!load_stl(asset.c_str(), &model) || model.objects.empty())
        throw std::runtime_error("cannot load " + asset);
    ModelObject *object = model.objects.front();
    // add_model -> load_model_objects places the STL on an empty plate at the bed center.
    place_fresh_object(object, config);
    object->ensure_on_bed();
    const BoundingBoxf3 obb = object->bounding_box_exact();
    const BoundingBoxf bed = bed_extents(config);
    object->translate_instances(Vec3d(bed.center().x() - obb.center().x(), -obb.min.y(), 0.0));
    config.set_key_value("nozzle_temperature_initial_layer", new ConfigOptionInts(1, static_cast<int>(temps.front())));
    config.set_key_value("nozzle_temperature", new ConfigOptionInts(1, static_cast<int>(temps.front())));
    object->config.set_key_value("brim_type", new ConfigOptionEnum<BrimType>(btNoBrim));
    object->config.set_key_value("seam_slope_type", new ConfigOptionEnum<SeamScarfType>(SeamScarfType::None));
    object->config.set_key_value("overhang_reverse", new ConfigOptionBool(false));
    config.set_key_value("resonance_avoidance", new ConfigOptionBool(false));

    const auto *angle_opt = config.option<ConfigOptionFloat>("belt_slice_rotation_angle");
    const double angle = angle_opt == nullptr ? 45.0 : angle_opt->value;
    const double zone_topz = pitch_y * std::cos(angle * M_PI / 180.0);
    const auto *layer_opt = config.option<ConfigOptionFloat>("layer_height");
    const double layer_h = layer_opt == nullptr ? 0.2 : layer_opt->value;
    const double into_provino = 70.0 * layer_h;
    Json gcodes = Json::array();
    for (size_t i = 1; i < temps.size(); ++i) {
        const double pz = double(i) * zone_topz + into_provino;
        gcodes.push_back({
            {"print_z", pz},
            {"type", "Custom"},
            {"extruder", 1},
            {"color", ""},
            {"extra", "M104 S" + std::to_string(temps[i]) + " ; belt temp zone " + std::to_string(temps[i])},
        });
    }
    return {
        {"settings", prepared_config_settings(config)},
        {"object_config", object_config_json(*object)},
        {"geometry", geometry_json(model)},
        {"custom_gcodes", gcodes},
    };
}

// Headless Print::set_calib_params + Print::apply/validate/process/export_gcode.
// The input is the same 3MF the CLIs load; the parameters enter only the live
// Print, never the project settings.
int main(int argc, char **argv)
{
    if (argc < 9 || argc > 10) {
        std::cerr << "usage: calibration-probe none|temp_tower start end input.3mf resources data-dir output.gcode result.json\n";
        return 2;
    }
    const tbb::global_control lanes(tbb::global_control::max_allowed_parallelism, 4);
    const std::string mode = argv[1];
    const double start = std::stod(argv[2]);
    const double end = std::stod(argv[3]);
    Json result = {{"schema", 1}, {"source_pin", "40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19"},
                   {"mode", mode}, {"start", start}, {"end", end}, {"ok", false}};
    try {
        if (mode != "none" && mode != "temp_tower" && mode != "temp_prepare" &&
            mode != "belt_standard" && mode != "belt_overhang")
            throw std::runtime_error("unsupported calibration mode: " + mode);
        set_resources_dir(argv[5]);
        set_data_dir(argv[6]);
        set_temporary_dir(argv[6]);

        DynamicPrintConfig saved;
        Model model = load_model(argv[4], saved);
        DynamicPrintConfig config = DynamicPrintConfig::full_print_config();
        config.apply(saved);
        if (mode == "temp_prepare" || mode == "belt_standard" || mode == "belt_overhang") {
            const bool resize = argc < 10 || std::stoi(argv[9]) != 0;
            Json prepared;
            if (mode == "temp_prepare")
                prepared = prepare_upright(config, argv[5], start, end, resize);
            else if (mode == "belt_standard")
                prepared = prepare_belt_standard(config, argv[5], start, end);
            else
                prepared = prepare_belt_overhang(config, argv[5], start, end);
            result["ok"] = true;
            result["prepare"] = prepared;
            std::ofstream(argv[7]) << result.dump(2) << '\n';
            std::ofstream(argv[8]) << result.dump(2) << '\n';
            return 0;
        }
        Print print;
        for (ModelObject *object : model.objects) {
            print.auto_assign_extruders(object);
            for (ModelInstance *instance : object->instances)
                instance->use_loaded_id_for_label = true;
        }
        print.apply(model, config);
        const std::string printer_model = config.opt_string("printer_model", true);
        print.is_BBL_printer() = printer_model.compare(0, 9, "Bambu Lab") == 0;
        std::vector<StringObjectException> warnings;
        const StringObjectException validation = print.validate(&warnings);
        for (const auto &warning : warnings)
            std::cerr << warning.string << '\n';
        if (!validation.string.empty())
            throw std::runtime_error(validation.string);
        if (mode == "temp_tower") {
            Calib_Params params;
            params.mode = CalibMode::Calib_Temp_Tower;
            params.start = start;
            params.end = end;
            print.set_calib_params(params);
        }
        print.set_status_silent();
        print.process();
        GCodeProcessorResult processed;
        const std::string gcode_path = print.export_gcode(argv[7], &processed, nullptr);
        const std::string gcode = read_bytes(gcode_path.c_str());
        if (gcode.empty())
            throw std::runtime_error("Print::export_gcode produced an empty file");
        result["gcode"] = gcode_path;
        result["bytes"] = gcode.size();
        result["ok"] = true;
    } catch (const std::exception &error) {
        result["exception"] = error.what();
        std::cerr << error.what() << '\n';
        std::ofstream(argv[8]) << result.dump(2) << '\n';
        return 1;
    }
    std::ofstream(argv[8]) << result.dump(2) << '\n';
    return 0;
}
