// Upstream Preset.cpp oracle for the generic preset editor. The functions
// compared here are the pinned tree's own PresetCollection::dirty_options,
// deep_diff, save_current_preset, delete_current_preset and
// SavePresetDialog::check_preset_name (extracted by the recipe).
#include "libslic3r/Config.hpp"
#include "libslic3r/Preset.hpp"
#include "libslic3r/PresetBundle.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "libslic3r/I18N.hpp"
#include "libslic3r/Semver.hpp"
#include <boost/filesystem.hpp>
#include <boost/algorithm/string/case_conv.hpp>
#include <nlohmann/json.hpp>
#include <cstdio>
#include <cstdlib>
#include <fstream>
#include <iostream>
#include <memory>
#include <string>
#include <vector>

using namespace Slic3r;
using Json = nlohmann::json;
using wxString = std::string;
#define _L(x) std::string(x)
#define _u8L(x) std::string(x)
#define _(x) std::string(x)
namespace Slic3r {
enum class PresetNameStatus { Valid, Warning, Invalid };
std::string from_u8(const std::string &s) { return s; }
const char *PresetBundle::ORCA_DEFAULT_FILAMENT_PLACEHOLDER = "Default Filament";
const char *PresetBundle::ORCA_FILAMENT_LIBRARY = "OrcaFilamentLibrary";
}
#include "PresetEditorNameCheck.inc"

static std::string temp_dir() {
    char pattern[] = "/tmp/preset-editor-probe-XXXXXX";
    char *dir = mkdtemp(pattern);
    if (!dir) throw std::runtime_error("mkdtemp failed");
    return dir;
}

static DynamicPrintConfig load_config(const Json &object) {
    static int serial = 0;
    std::string path = temp_dir() + "/config-" + std::to_string(++serial) + ".json";
    std::ofstream out(path, std::ios::binary);
    out << object.dump();
    out.close();
    DynamicPrintConfig config;
    std::map<std::string, std::string> key_values;
    std::string reason;
    config.load_from_json(path, ForwardCompatibilitySubstitutionRule::Enable, key_values, reason);
    if (!reason.empty()) throw std::runtime_error("config load failed: " + reason);
    return config;
}

static Preset::Type type_of(const Json &input) {
    const std::string type = input.at("type").get<std::string>();
    if (type == "process") return Preset::TYPE_PRINT;
    if (type == "machine") return Preset::TYPE_PRINTER;
    if (type == "filament") return Preset::TYPE_FILAMENT;
    throw std::runtime_error("unknown preset type");
}

struct ProbeCollection : PresetCollection {
    using PresetCollection::PresetCollection;
    void refresh_aliases() { update_map_alias_to_profile_name(); }
};

static std::unique_ptr<ProbeCollection> make_collection(Preset::Type type, const std::string &dir) {
    std::unique_ptr<ProbeCollection> collection;
    switch (type) {
    case Preset::TYPE_PRINT:
        collection = std::make_unique<ProbeCollection>(type, Preset::print_options(),
            static_cast<const PrintRegionConfig &>(FullPrintConfig::defaults()));
        break;
    case Preset::TYPE_FILAMENT:
        collection = std::make_unique<ProbeCollection>(type, Preset::filament_options(),
            static_cast<const PrintRegionConfig &>(FullPrintConfig::defaults()), "Default Filament");
        break;
    case Preset::TYPE_PRINTER:
        collection = std::make_unique<ProbeCollection>(type, Preset::printer_options(),
            static_cast<const PrintRegionConfig &>(FullPrintConfig::defaults()), "Default Printer");
        break;
    default: throw std::runtime_error("unsupported type");
    }
    PresetsConfigSubstitutions substitutions;
    collection->load_presets(dir, type == Preset::TYPE_PRINT ? "process" : type == Preset::TYPE_FILAMENT ? "filament" : "printer",
        substitutions, ForwardCompatibilitySubstitutionRule::Disable);
    return collection;
}

static void load_presets(PresetCollection &collection, const Json &input, const std::string &dir) {
    const std::string subdir = collection.type() == Preset::TYPE_PRINT ? "process" :
        collection.type() == Preset::TYPE_FILAMENT ? "filament" : "printer";
    for (const Json &item : input.at("presets")) {
        const std::string name = item.at("name").get<std::string>();
        DynamicPrintConfig config = load_config(item.at("config"));
        Semver version = Semver::parse(item.value("version", "2.5.5.0")).value_or(Semver());
        Preset &preset = collection.load_preset(dir + "/" + subdir + "/" + name + ".json", name, std::move(config), false, version);
        preset.is_system = item.value("system", false);
        preset.is_project_embedded = item.value("project", false);
        preset.is_external = item.value("external", false);
        preset.is_compatible = item.value("compatible", true);
        preset.is_visible = true;
        preset.alias = item.value("alias", "");
    }
    static_cast<ProbeCollection &>(collection).refresh_aliases();
}

static Json run(const Json &input) {
    const std::string command = input.at("command").get<std::string>();
    const std::string dir = temp_dir();
    if (command == "dirty") {
        Preset::Type type = type_of(input);
        auto collection = make_collection(type, dir);
        Preset edited(type, "Edited", false);
        Preset reference(type, "Reference", false);
        edited.config = load_config(input.at("edited"));
        reference.config = load_config(input.at("reference"));
        auto keys = PresetCollection::dirty_options(&edited, &reference, input.value("deep", true));
        return keys;
    }
    if (command == "name") {
        Preset::Type type = type_of(input);
        auto collection = make_collection(type, dir);
        load_presets(*collection, input, dir);
        if (input.contains("selected") && !input.at("selected").get<std::string>().empty())
            collection->select_preset_by_name(input.at("selected").get<std::string>(), true);
        wxString info;
        PresetNameStatus status = check_preset_name(*collection, input.at("name").get<std::string>(), info);
        return Json{{"status", status == PresetNameStatus::Valid ? "valid" : status == PresetNameStatus::Warning ? "warning" : "invalid"},
            {"message", info}};
    }
    if (command == "save") {
        Preset::Type type = type_of(input);
        auto collection = make_collection(type, dir);
        load_presets(*collection, input, dir);
        collection->select_preset_by_name(input.at("selected").get<std::string>(), true);
        if (input.contains("edited"))
            collection->get_edited_preset().config = load_config(input.at("edited"));
        const std::string new_name = input.at("new_name").get<std::string>();
        const bool detach = input.value("detach", false);
        const bool project = input.value("save_to_project", false);
        collection->save_current_preset(new_name, detach, project, nullptr);
        Preset *saved = collection->find_preset(new_name, false);
        if (!saved) return Json{{"saved", nullptr}};
        if (project) {
            std::unique_ptr<Preset> differed(collection->get_preset_differed_for_save(*saved));
            if (!differed) return Json{{"saved", nullptr}};
            std::ostringstream out;
            differed->config.save_to_json(out, saved->name, "project", differed->version.to_string());
            return Json{{"saved", Json::parse(out.str())}};
        }
        std::ifstream file(saved->file, std::ios::binary);
        if (!file) return Json{{"saved", nullptr}, {"file", saved->file}};
        std::string text((std::istreambuf_iterator<char>(file)), std::istreambuf_iterator<char>());
        return Json{{"saved", Json::parse(text)}};
    }
    if (command == "delete") {
        Preset::Type type = type_of(input);
        auto collection = make_collection(type, dir);
        load_presets(*collection, input, dir);
        const std::string selected = input.at("selected").get<std::string>();
        collection->select_preset_by_name(selected, true);
        bool removed = collection->delete_current_preset();
        std::vector<std::string> names;
        for (const Preset &preset : *collection) names.push_back(preset.name);
        return Json{{"removed", removed}, {"names", names}};
    }
    throw std::runtime_error("unknown command");
}

int main(int argc, char **argv) {
    try {
        if (argc != 2) throw std::runtime_error("usage: preset-editor-probe INPUT.json");
        std::ifstream file(argv[1], std::ios::binary);
        Json input = Json::parse(file);
        std::cout << run(input).dump() << '\n';
        return 0;
    } catch (const std::exception &error) {
        std::cerr << "preset-editor-probe: " << error.what() << '\n';
        return 1;
    }
}
