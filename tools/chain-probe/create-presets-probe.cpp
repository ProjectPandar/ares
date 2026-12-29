// Upstream CreatePresetsDialog.cpp oracle: cut helper functions and the
// generate_process_presets_data loop from the pinned source, compiled with
// Preset.cpp's clone/alias/save code.
#include "libslic3r/Config.hpp"
#include "libslic3r/Preset.hpp"
#include "libslic3r/PresetBundle.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "libslic3r/I18N.hpp"
#include "libslic3r/Semver.hpp"
#include <nlohmann/json.hpp>
#include <algorithm>
#include <cctype>
#include <cmath>
#include <openssl/evp.h>
#include <openssl/md5.h>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <map>
#include <string>
#include <unordered_map>
#include <vector>

using namespace Slic3r;
using Json = nlohmann::json;
#define _L(x) std::string(x)
#define BOOST_LOG_TRIVIAL(level) if (false) std::cerr
namespace Slic3r {
std::string from_u8(const std::string &s) { return s; }
#include "CreatePresetHelpers.inc"
}
using namespace Slic3r;

static void generate_process_presets_data(std::vector<Preset const *> presets, float nozzle_dia) {
#include "CreateProcess.inc"
}

static DynamicPrintConfig load_config(const Json &object) {
    static int serial = 0;
    std::filesystem::path path = std::filesystem::temp_directory_path() /
        ("create-presets-config-" + std::to_string(++serial) + ".json");
    std::ofstream out(path, std::ios::binary);
    out << object.dump();
    out.close();
    DynamicPrintConfig config;
    std::map<std::string, std::string> key_values;
    std::string reason;
    config.load_from_json(path.string(), ForwardCompatibilitySubstitutionRule::Enable, key_values, reason);
    if (!reason.empty()) throw std::runtime_error("config load failed: " + reason);
    return config;
}

int main(int argc, char **argv) {
    if (argc != 2) return 2;
    Json input = Json::parse(std::ifstream(argv[1]));
    Json output;
    if (input.at("command") == "helpers") {
        std::string vendor = input.value("vendor", "");
        std::string serial = input.value("serial", "");
        std::string type = input.value("type", "PLA");
        std::string vendor2 = vendor;
        std::string serial2 = serial;
        std::string tv = remove_special_key(vendor2);
        std::string ts = remove_special_key(serial2);
        std::string ty = type == "PLA-AERO" ? "PLA Aero" : type;
        std::string name = tv + " " + ty + " " + ts;
        std::string preset_at = name + " @Acme M 0.4 nozzle";
        output = {
            {"vendor", tv},
            {"serial", ts},
            {"digits", str_is_all_digit(tv)},
            {"name", name},
            {"md5", calculate_md5(vendor + " " + type + " " + serial)},
            {"filament_name", get_filament_name(preset_at)},
            {"machine_name", get_machine_name(preset_at)},
            {"vendor_name", get_vendor_name(name)},
            {"nozzle", get_printer_nozzle_diameter("Acme M 0.6 nozzle")},
        };
    } else if (input.at("command") == "process") {
        std::vector<Preset> owned;
        std::vector<Preset const *> presets;
        for (const Json &item : input.at("presets")) {
            Preset preset(Preset::TYPE_PRINT, item.at("name").get<std::string>(), false);
            preset.config = load_config(item.at("config"));
            owned.push_back(std::move(preset));
        }
        for (const Preset &preset : owned) presets.push_back(&preset);
        generate_process_presets_data(presets, input.at("nozzle").get<float>());
        Json result = Json::array();
        for (const Preset *preset : presets) {
            Json keys = Json::object();
            for (const std::string &key : {"layer_height", "initial_layer_print_height",
                     "line_width", "initial_layer_line_width", "outer_wall_line_width",
                     "inner_wall_line_width", "top_surface_line_width", "sparse_infill_line_width",
                     "internal_solid_infill_line_width", "support_line_width", "wall_loops",
                     "top_shell_layers", "bottom_shell_layers"})
                keys[key] = preset->config.option(key)->serialize();
            result.push_back(keys);
        }
        output = result;
    }
    std::cout << output.dump() << "\n";
    return 0;
}
