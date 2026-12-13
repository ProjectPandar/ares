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

static Json extruders_json(const Model &model)
{
    Json objects = Json::array();
    for (const ModelObject *object : model.objects) {
        const ConfigOption *extruder = object->config.option("extruder");
        Json volumes = Json::array();
        for (const ModelVolume *volume : object->volumes) {
            const ConfigOption *option = volume->config.option("extruder");
            volumes.push_back(option ? Json(option->getInt()) : Json(nullptr));
        }
        objects.push_back({{"name", object->name},
                           {"extruder", extruder ? Json(extruder->getInt()) : Json(nullptr)},
                           {"volumes", volumes}});
    }
    return objects;
}
static Json slice_whole(Model model, const DynamicPrintConfig &config, const std::string &path)
{
    DynamicPrintConfig print_config = DynamicPrintConfig::full_print_config();
    print_config.apply(config);
    // The CLI sets the per-nozzle auto-map default only for more than one nozzle
    // (OrcaSlicer.cpp:6932-6969).
    {
        auto *ams = print_config.option<ConfigOptionStrings>("extruder_ams_count", true);
        const auto *nozzles = print_config.option<ConfigOptionFloats>("nozzle_diameter");
        if (ams->values.empty() && nozzles != nullptr && nozzles->values.size() > 1)
            ams->values.assign(nozzles->values.size(), "1#0|4#1");
    }
    Print print;
    for (ModelObject *object : model.objects) {
        print.auto_assign_extruders(object);
        // The CLI labels objects by their loaded ids (OrcaSlicer.cpp:6583).
        for (ModelInstance *instance : object->instances)
            instance->use_loaded_id_for_label = true;
    }
    print.apply(model, print_config);
    // OrcaSlicer.cpp:6990-7005 sets the BBL flag from printer_model before validation.
    print.is_BBL_printer() = print_config.opt_string("printer_model", true).compare(0, 9, "Bambu Lab") == 0;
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

// The live model an undo restores: bbs_3mf.cpp:2376-2384 resets an object
// extruder above the saved filament count to 1 while loading, so "restore"
// writes the requested extruder back onto every object after the load, as
// UndoRedo::StackImpl::load_snapshot (UndoRedo.cpp:1009-1022) puts the
// snapshot's ModelObject config back without that reset. "loaded" slices the
// load result unchanged.
int main(int argc, char **argv)
{
    if (argc != 8) {
        std::cerr << "usage: extruder-clip-actions loaded|restore extruder input.3mf resources data-dir output.gcode output.json\n";
        return 2;
    }
    const tbb::global_control lanes(tbb::global_control::max_allowed_parallelism, 4);
    const std::string mode = argv[1];
    if (mode != "loaded" && mode != "restore")
        return 2;
    const int extruder = std::stoi(argv[2]);
    Json result = {{"schema", 1}, {"source_pin", "40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19"},
                   {"mode", mode}, {"ok", false}};
    try {
        set_resources_dir(argv[4]);
        set_data_dir(argv[5]);
        set_temporary_dir(argv[5]);
        result["input_sha1"] = sha1_bytes(read_bytes(argv[3]));
        DynamicPrintConfig config;
        Model model = load_model(argv[3], config);
        if (model.objects.empty())
            throw std::runtime_error("fixture must contain an object");
        const auto *filaments = config.option<ConfigOptionStrings>("filament_settings_id");
        result["filament_count"] = filaments ? filaments->values.size() : 0;
        result["loaded"] = extruders_json(model);
        if (mode == "restore")
            for (ModelObject *object : model.objects)
                object->config.set_key_value("extruder", new ConfigOptionInt(extruder));
        result["sliced"] = extruders_json(model);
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
