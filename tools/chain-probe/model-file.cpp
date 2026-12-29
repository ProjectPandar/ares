#define NANOSVG_IMPLEMENTATION
#include "nanosvg/nanosvg.h"
#include "libslic3r/Format/bbs_3mf.hpp"
#include "libslic3r/Geometry.hpp"
#include "libslic3r/Model.hpp"
#include "libslic3r/Preset.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "libslic3r/Utils.hpp"
#include <boost/algorithm/string/predicate.hpp>
#include <nlohmann/json.hpp>
#include <fstream>
#include <iostream>
#include <memory>
#include <string>
#include <vector>

using namespace Slic3r;
using Json = nlohmann::json;

static std::string leaf_name(const std::string &path)
{
    size_t slash = path.find_last_of("/\\");
    return slash == std::string::npos ? path : path.substr(slash + 1);
}

static bool ends_with_ci(const std::string &value, const std::string &suffix)
{
    return boost::algorithm::iends_with(value, suffix);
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

static const char *format_of(const std::string &path)
{
    if (ends_with_ci(path, ".stl")) return "stl";
    if (ends_with_ci(path, ".oltp")) return "oltp";
    if (ends_with_ci(path, ".obj")) return "obj";
    if (ends_with_ci(path, ".amf")) return "amf";
    if (ends_with_ci(path, ".drc")) return "drc";
    return nullptr;
}

int main(int argc, char **argv)
{
    if (argc != 9) {
        std::cerr << "usage: model-file-actions input preferred_deg bed_x bed_y unit_answer merge out.3mf info.json\n";
        return 2;
    }
    const std::string path = argv[1];
    const double preferred = std::stod(argv[2]);
    const double bed_x = std::stod(argv[3]);
    const double bed_y = std::stod(argv[4]);
    const std::string answer = argv[5];
    const bool merge = std::string(argv[6]) == "1";
    const char *out_3mf = argv[7];
    const char *out_json = argv[8];
    const char *format = format_of(path);
    Json info;
    info["format"] = format ? format : "";
    try {
        if (format == nullptr)
            throw std::runtime_error("Unknown file format: input file must have .stl, .obj, or .amf(.xml) extension.");
        DynamicPrintConfig read_config;
        ConfigSubstitutionContext substitutions{ForwardCompatibilitySubstitutionRule::EnableSilent};
        PlateDataPtrs plates;
        std::vector<Preset *> presets;
        bool is_xxx = false;
        Semver version;
        Model model = Model::read_from_file(
            path, &read_config, &substitutions, LoadStrategy::LoadModel, &plates, &presets,
            &is_xxx, &version, nullptr, nullptr, nullptr, 0);
        for (Preset *preset : presets) delete preset;
        for (PlateData *plate : plates) delete plate;
        const bool type_any_amf = ends_with_ci(path, ".amf");
        const bool imperial = type_any_amf && is_xxx;
        const std::string leaf = leaf_name(path);
        for (ModelObject *object : model.objects)
            if (object->name.empty())
                object->name = leaf;
        for (ModelObject *object : model.objects)
            object->rotate(Geometry::deg2rad(preferred), Axis::Z);
        const int removed = model.removed_objects_with_zero_volume();
        info["useInches"] = imperial;
        info["zeroVolumeRemoved"] = removed;
        info["mustNotCenter"] = type_any_amf;
        info["colorsDropped"] = model.texture_mesh != nullptr;
        std::string hint;
        if (imperial) {
            model.convert_from_imperial_units(false);
        } else if (model.looks_like_saved_in_meters()) {
            hint = "meters";
            if (answer == "meters")
                model.convert_from_meters(true);
        } else if (model.looks_like_imperial_units()) {
            hint = "inches";
            if (answer == "inches")
                model.convert_from_imperial_units(true);
        }
        if (hint.empty())
            info["unitHint"] = nullptr;
        else
            info["unitHint"] = hint;
        const bool multipart = model.looks_like_multipart_object();
        info["multipart"] = multipart;
        info["objectNames"] = Json::array();
        for (const ModelObject *object : model.objects)
            info["objectNames"].push_back(object->name);
        if (multipart && merge)
            model.convert_multipart_object(1);
        for (ModelObject *object : model.objects) {
            if (!type_any_amf)
                object->center_around_origin(false);
            if (!object->instances.empty())
                object->ensure_on_bed(false);
        }
        ModelInstancePtrs new_instances;
        for (ModelObject *object : model.objects) {
            object->sort_volumes(true);
            if (object->instances.empty()) {
                object->center_around_origin();
                new_instances.emplace_back(object->add_instance());
            }
            object->auto_drop = true;
            object->ensure_on_bed(false);
        }
        for (ModelInstance *instance : new_instances) {
            const Vec3d offset = instance->get_offset();
            instance->set_offset(Vec3d(bed_x, bed_y, offset(2)));
        }
        DynamicPrintConfig config = DynamicPrintConfig::full_print_config();
        std::string out_dir(out_3mf);
        const size_t slash = out_dir.find_last_of("/\\");
        set_temporary_dir(slash == std::string::npos ? "." : out_dir.substr(0, slash));
        store_project(out_3mf, model, config);
        info["error"] = nullptr;
    } catch (const std::exception &error) {
        info["error"] = error.what();
    }
    std::ofstream out(out_json);
    out << info.dump(2) << std::endl;
    return 0;
}
