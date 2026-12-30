// Original library oracle for bed assets: PresetUtils::system_printer_bed_model/texture,
// PresetBundle::get_stl_model_for_printer_model/get_texture_for_printer_model and
// Bed3D::detect_type (cut from 3DBed.cpp by the recipe).
#include "libslic3r/ClipperUtils.hpp"
#include "libslic3r/Config.hpp"
#include "libslic3r/Preset.hpp"
#include "libslic3r/PresetBundle.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "libslic3r/Utils.hpp"
#include <nlohmann/json.hpp>
#include <algorithm>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <set>
#include <string>
#include <tuple>
#include <vector>

using namespace Slic3r;
using Json = nlohmann::json;

namespace Slic3r { namespace GUI {
struct ProbeApp {
    PresetBundle* preset_bundle = nullptr;
};
static ProbeApp g_probe_app;
ProbeApp& wxGetApp() { return g_probe_app; }

struct Bed3D {
    enum Type { System, Custom };
    static std::tuple<Type, std::string, std::string> detect_type(const Pointfs& shape);
};
#include "bed_detect_type.inc"
} }

static std::string read_file(const std::filesystem::path& path) {
    std::ifstream in(path, std::ios::binary);
    return std::string((std::istreambuf_iterator<char>(in)), std::istreambuf_iterator<char>());
}

static Json detect_json(PresetBundle& bundle, const Pointfs& shape) {
    GUI::g_probe_app.preset_bundle = &bundle;
    auto [type, model, texture] = GUI::Bed3D::detect_type(make_counter_clockwise(shape));
    return Json{{"type", type == GUI::Bed3D::System ? "system" : "custom"},
                {"model", model}, {"texture", texture}};
}

static Pointfs area_of(const Preset& preset) {
    const auto* option = preset.config.opt<ConfigOptionPoints>("printable_area");
    return option ? option->values : Pointfs{};
}

static std::string temp_dir() {
    char pattern[] = "/tmp/bed-assets-probe-XXXXXX";
    char* dir = mkdtemp(pattern);
    if (!dir) throw std::runtime_error("mkdtemp failed");
    return dir;
}

static void add_user_printer(PresetBundle& bundle, const std::string& dir, const Json& document) {
    const std::filesystem::path path = std::filesystem::path(dir) / (document.at("name").get<std::string>() + ".json");
    std::ofstream out(path, std::ios::binary);
    out << document.dump();
    out.close();
    std::string file = path.string();
    PresetsConfigSubstitutions substitutions;
    int overwrite = 3;
    std::vector<std::string> result;
    bundle.import_json_presets(
        substitutions, file, [](const std::string&) { return 3; },
        ForwardCompatibilitySubstitutionRule::Enable, overwrite, result);
}

int main(int argc, char** argv) {
    if (argc != 2) return 2;
    const std::filesystem::path resources = std::filesystem::absolute(argv[1]);
    const std::filesystem::path profiles = resources / "profiles";
    const std::string data = temp_dir();
    set_resources_dir(resources.string());
    set_data_dir(data);

    std::vector<PresetBundle::VendorSource> sources;
    for (const auto& entry : std::filesystem::directory_iterator(profiles)) {
        if (entry.path().extension() != ".json") continue;
        Json index;
        try { index = Json::parse(read_file(entry.path())); } catch (...) { continue; }
        if (!index.contains("name") || !index["name"].is_string()) continue;
        sources.push_back(PresetBundle::VendorSource{entry.path().stem().string(), boost::filesystem::path(profiles.string())});
    }
    std::sort(sources.begin(), sources.end(), [](const auto& left, const auto& right) { return left.name < right.name; });

    PresetBundle bundle;
    bundle.set_generate_vendor_caches(false);
    std::vector<std::string> failed;
    auto [substitutions, errors] = bundle.load_vendors(
        sources, ForwardCompatibilitySubstitutionRule::Enable, false, nullptr, &failed);
    if (!errors.empty()) std::cerr << errors << "\n";
    bundle.update_user_presets_directory(DEFAULT_USER_FOLDER_NAME);
    GUI::g_probe_app.preset_bundle = &bundle;

    Json output = Json::object();
    Json printers = Json::array();
    for (const Preset& preset : bundle.printers) {
        if (!preset.is_system) continue;
        bundle.printers.select_preset_by_name(preset.name, true);
        Preset& edited = bundle.printers.get_edited_preset();
        const Pointfs shape = area_of(edited);
        Json entry = {
            {"name", preset.name},
            {"model", PresetUtils::system_printer_bed_model(preset)},
            {"texture", PresetUtils::system_printer_bed_texture(preset)},
            {"bed_type_logo", bundle.is_bbl_vendor()},
            {"cali_lines", edited.has_cali_lines(&bundle)},
            {"detect_type", detect_json(bundle, shape)},
        };
        printers.push_back(entry);
    }
    output["system_printers"] = printers;

    std::set<std::string> names;
    std::set<std::string> ids;
    for (const auto& [vendor, profile] : bundle.vendors) {
        for (const auto& model : profile.models) {
            if (!model.name.empty()) names.insert(model.name);
            if (!model.id.empty()) ids.insert(model.id);
        }
    }
    Json models = Json::array();
    for (const std::string& name : names) {
        models.push_back({
            {"name", name},
            {"stl", bundle.get_stl_model_for_printer_model(name)},
            {"texture", bundle.get_texture_for_printer_model(name)},
        });
    }
    output["model_names"] = models;

    Json ids_out = Json::array();
    for (const std::string& id : ids) {
        ids_out.push_back({
            {"id", id},
            {"stl", bundle.get_stl_model_for_printer_model(id)},
            {"texture", bundle.get_texture_for_printer_model(id)},
        });
    }
    output["model_ids"] = ids_out;

    // User printers that inherit a system printer: area equal, area changed,
    // printer_model changed, and custom bed files.
    const std::string system_name = printers.empty() ? std::string() : printers[0]["name"].get<std::string>();
    const std::string system_model = printers.empty() ? std::string() : printers[0]["model"].get<std::string>();
    const auto* system_preset = bundle.printers.find_preset(system_name, false);
    Json users = Json::array();
    if (system_preset != nullptr) {
        const Pointfs system_area = area_of(*system_preset);
        const std::string printer_model = system_preset->config.opt_string("printer_model");
        const Json base = {
            {"type", "machine"}, {"from", "User"}, {"version", "2.5.5.0"},
            {"instantiation", "true"}, {"printer_variant", "0.4"}, {"nozzle_diameter", {"0.4"}},
            {"inherits", system_name},
        };
        struct UserCase { const char* name; Json extra; Pointfs shape; };
        Pointfs changed_area = system_area;
        if (!changed_area.empty()) {
            for (auto& point : changed_area) point.y() -= 10.0;
        }
        std::vector<UserCase> cases = {
            {"Probe User Equal", Json::object(), system_area},
            {"Probe User Area Changed", Json{{"printable_area", {"0x0", "200x0", "200x150", "0x150"}}}, {}},
            {"Probe User Model Changed", Json{{"printer_model", "A1"}}, system_area},
            {"Probe User Custom Files", Json{{"bed_custom_model", "custom.STL"}, {"bed_custom_texture", "custom.PNG"}}, system_area},
        };
        for (const UserCase& item : cases) {
            Json document = base;
            document["name"] = item.name;
            document["printer_settings_id"] = item.name;
            for (auto it = item.extra.begin(); it != item.extra.end(); ++it) document[it.key()] = it.value();
            add_user_printer(bundle, data, document);
            Preset* added = bundle.printers.find_preset(item.name, false);
            if (added == nullptr) continue;
            bundle.printers.select_preset_by_name(item.name, true);
            Pointfs shape = item.shape;
            if (std::string(item.name) == "Probe User Area Changed") shape = area_of(bundle.printers.get_edited_preset());
            Json entry = {
                {"name", item.name},
                {"detect_type", detect_json(bundle, shape)},
                {"model_option", bundle.printers.get_edited_preset().config.opt_string("bed_custom_model")},
                {"texture_option", bundle.printers.get_edited_preset().config.opt_string("bed_custom_texture")},
            };
            users.push_back(entry);
        }
    }
    output["user_printers"] = users;
    std::cout << output.dump() << "\n";
    std::filesystem::remove_all(data);
    return 0;
}
