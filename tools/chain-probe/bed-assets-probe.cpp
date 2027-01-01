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
#include <array>
#include <cmath>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <set>
#include <sstream>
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

static std::string point_string(double value) {
    if (value == std::floor(value)) return std::to_string(static_cast<long long>(value));
    std::ostringstream out;
    out << value;
    return out.str();
}

static Json area_json(const Pointfs& area) {
    Json list = Json::array();
    for (const auto& point : area)
        list.push_back(point_string(point.x()) + "x" + point_string(point.y()));
    return list;
}

static std::array<double, 4> rect_of(const std::string& text) {
    std::array<double, 4> out{0, 0, 0, 0};
    std::string cleaned;
    for (char c : text) if (c != ' ') cleaned.push_back(c);
    std::vector<std::string> fields;
    std::stringstream stream(cleaned);
    std::string field;
    while (std::getline(stream, field, ',')) fields.push_back(field);
    if (fields.size() != 4) return out;
    for (size_t index = 0; index < 4; ++index) {
        try { out[index] = std::stod(fields[index]); } catch (...) { return {0, 0, 0, 0}; }
    }
    return out;
}

struct BedRow {
    const char* bed_type;
    const char* kind;
    double single[4];
    const char* left;
    bool longer;
    bool pct;
};

static const BedRow BED_ROWS[] = {
    {"Cool Plate", "pc", {10, 130, 10, 110}, "bbl_bed_pc_left.svg", false, false},
    {"Engineering Plate", "ep", {7.5, 90, 12.5, 150}, "bbl_bed_ep_left.svg", true, false},
    {"High Temp Plate", "pei", {7.5, 50, 12.5, 190}, "bbl_bed_pei_left.svg", false, false},
    {"Textured PEI Plate", "pte", {10, 80, 10, 160}, "bbl_bed_pte_left.svg", false, false},
    {"Textured Cool Plate", "pc", {10, 130, 10, 110}, "orca_bed_pct_left.svg", false, true},
    {"Supertack Plate", "st", {9, 70, 12.5, 170}, "bbl_bed_st_left.svg", true, false},
};

static Json bed_parts_json(const VendorProfile::PrinterModel& model, const Preset& edited, const char* bed_type) {
    const BedRow* row = nullptr;
    for (const BedRow& item : BED_ROWS) {
        if (std::string(item.bed_type) == bed_type) { row = &item; break; }
    }
    Json result = Json::array();
    if (row == nullptr) return result;
    const auto* nozzle_option = edited.config.opt<ConfigOptionFloats>("nozzle_diameter");
    const int nozzles = nozzle_option ? std::max<int>(1, int(nozzle_option->values.size())) : 1;
    const bool double_texture = nozzles > 1 || model.use_double_extruder_default_texture == "true";
    std::string label = bed_type;
    if (label == "Cool Plate") label = "Smooth Cool Plate";
    else if (label == "High Temp Plate") label = "Smooth High Temp Plate";
    else if (label == "Supertack Plate") label = "Cool Plate (SuperTack)";
    if (double_texture && std::find(model.not_support_bed_types.begin(), model.not_support_bed_types.end(), label) != model.not_support_bed_types.end()) {
        return result;
    }
    const Pointfs shape = area_of(edited);
    double min_x = 1e30, max_x = -1e30, min_y = 1e30, max_y = -1e30;
    for (const auto& point : shape) {
        min_x = std::min(min_x, point.x()); max_x = std::max(max_x, point.x());
        min_y = std::min(min_y, point.y()); max_y = std::max(max_y, point.y());
    }
    const double rate[2] = {
        double_texture ? 1.0 : (max_x - min_x) / 256.0,
        double_texture ? 1.0 : (max_y - min_y) / 256.0,
    };
    auto add = [&](std::array<double, 4> rect, const std::string& file) {
        result.push_back(Json{
            {"x", rect[0] * rate[0]}, {"y", rect[1] * rate[1]},
            {"w", rect[2] * rate[0]}, {"h", rect[3] * rate[1]}, {"file", file},
        });
    };
    const std::string& end = model.bottom_texture_end_name;
    const std::array<double, 4> bottom = rect_of(model.bottom_texture_rect);
    const std::array<double, 4> longer = rect_of(model.bottom_texture_rect_longer);
    const std::array<double, 4> middle = rect_of(model.middle_texture_rect);
    const std::string suffix = end.empty() ? "" : "_" + end;
    if (double_texture) {
        std::array<double, 4> head = {57, 300, 236.12, 10};
        std::string head_file = std::string("bbl_bed_") + row->kind + "_middle.svg";
        if (row->pct) {
            head = {row->single[0], row->single[1], row->single[2], row->single[3]};
            head_file = row->left;
        } else if (middle[2] > 0.0) {
            head = middle;
        }
        std::array<double, 4> tail;
        std::string tail_file = std::string("bbl_bed_") + row->kind + "_left_bottom.svg";
        if (!end.empty() && bottom[2] > 0.0) {
            tail = bottom;
            tail_file = std::string("bbl_bed_") + row->kind + "_bottom" + suffix + ".svg";
        } else if (row->longer && longer[2] > 0.0) {
            tail = longer;
        } else if (row->longer) {
            tail = {45, -14.5, 260, 8};
        } else {
            tail = {45, -14.5, 70, 8};
        }
        add(head, head_file);
        add(tail, tail_file);
    } else {
        std::array<double, 4> head = {row->single[0], row->single[1], row->single[2], row->single[3]};
        add(head, row->left);
        add({74, -10, 148, 12}, std::string("bbl_bed_") + row->kind + "_bottom" + suffix + ".svg");
    }
    return result;
}

static Pointfs rectangle(double width, double height) {
    Pointfs shape;
    shape.emplace_back(0.0, 0.0);
    shape.emplace_back(width, 0.0);
    shape.emplace_back(width, height);
    shape.emplace_back(0.0, height);
    return shape;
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

    Json bed_parts = Json::object();
    const char* part_models[] = {"Bambu Lab A1 mini", "Bambu Lab A2L", "Bambu Lab H2C", "Bambu Lab H2D",
                                 "Bambu Lab H2D Pro", "Bambu Lab H2S", "Bambu Lab P2S", "Bambu Lab X2D"};
    for (const char* model_name : part_models) {
        const VendorProfile::PrinterModel* model = nullptr;
        for (const auto& [vendor_id, profile] : bundle.vendors) {
            for (const auto& candidate : profile.models) {
                if (candidate.name == model_name) { model = &candidate; break; }
            }
            if (model != nullptr) break;
        }
        if (model == nullptr) continue;
        std::string printer_name;
        for (const Preset& preset : bundle.printers) {
            if (!preset.is_system) continue;
            if (preset.config.opt_string("printer_model") == model_name) { printer_name = preset.name; break; }
        }
        if (printer_name.empty()) continue;
        bundle.printers.select_preset_by_name(printer_name, true);
        const Preset& edited = bundle.printers.get_edited_preset();
        Json by_type = Json::object();
        for (const BedRow& row : BED_ROWS) {
            by_type[row.bed_type] = bed_parts_json(*model, edited, row.bed_type);
        }
        Json nozzle_values = Json::array();
        if (const auto* nozzles = edited.config.opt<ConfigOptionFloats>("nozzle_diameter")) {
            for (double value : nozzles->values) nozzle_values.push_back(value);
        }
        bed_parts[model_name] = Json{
            {"printer", printer_name},
            {"nozzle_diameter", nozzle_values},
            {"printable_area", area_json(area_of(edited))},
            {"bed_types", by_type},
        };
    }
    output["bed_parts"] = bed_parts;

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
    std::string system_name;
    for (const Json& entry : printers) {
        if (!entry["model"].get<std::string>().empty()) {
            system_name = entry["name"].get<std::string>();
            break;
        }
    }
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
            {"Probe User Model Changed", Json{{"printer_model", "Bambu Lab A1"}}, system_area},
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

    // Shape cases: the stored preset is selected; only the shape passed to
    // detect_type changes (the caller's edited printable_area).
    Json shape_cases = Json::array();
    auto add_shape_case = [&](const std::string& label, const std::string& printer_name, const Pointfs& shape) {
        if (bundle.printers.find_preset(printer_name, false) == nullptr) return;
        bundle.printers.select_preset_by_name(printer_name, true);
        shape_cases.push_back({
            {"label", label},
            {"printer", printer_name},
            {"area", area_json(shape)},
            {"detect_type", detect_json(bundle, shape)},
        });
    };
    if (system_preset != nullptr) {
        const Pointfs base_area = area_of(*system_preset);
        add_shape_case("smaller rectangle", system_name, rectangle(180.0, 180.0));
        Pointfs rotated;
        if (base_area.size() > 1) {
            for (size_t index = 1; index < base_area.size(); ++index) rotated.push_back(base_area[index]);
            rotated.push_back(base_area[0]);
        }
        add_shape_case("rotated start point", system_name, rotated);
        add_shape_case("user parent area", "Probe User Area Changed", base_area);
    }
    output["shape_cases"] = shape_cases;
    std::cout << output.dump() << "\n";
    std::filesystem::remove_all(data);
    return 0;
}
