#include "libslic3r/Format/bbs_3mf.hpp"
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

// Headless Print::set_calib_params + Print::apply/validate/process/export_gcode.
// The input is the same 3MF the CLIs load; the parameters enter only the live
// Print, never the project settings.
int main(int argc, char **argv)
{
    if (argc != 9) {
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
        if (mode != "none" && mode != "temp_tower")
            throw std::runtime_error("unsupported calibration mode: " + mode);
        set_resources_dir(argv[5]);
        set_data_dir(argv[6]);
        set_temporary_dir(argv[6]);

        DynamicPrintConfig saved;
        Model model = load_model(argv[4], saved);
        DynamicPrintConfig config = DynamicPrintConfig::full_print_config();
        config.apply(saved);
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
