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
#include <set>
#include <sstream>
#include <unistd.h>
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
#include "CreatePresetDefs.inc"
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


static float sort_nozzle_of(const std::string &name) {
    size_t idx = name.find(" nozzle");
    if (idx == std::string::npos) return 0.0f;
    std::string before = name.substr(0, idx);
    size_t sp = before.find_last_of(' ');
    std::string text = sp == std::string::npos ? before : before.substr(sp + 1);
    static const std::map<std::string, float> values = {{"0.15",0.15f},{"0.2",0.2f},{"0.25",0.25f},{"0.3",0.3f},{"0.35",0.35f},{"0.4",0.4f},{"0.5",0.5f},{"0.6",0.6f},{"0.75",0.75f},{"0.8",0.8f},{"1.0",1.0f},{"1.2",1.2f},{"1.75",1.75f}};
    auto it = values.find(text);
    return it == values.end() ? 0.0f : it->second;
}
static void sort_printers_cpp(std::vector<std::string> &v) {
    std::stable_sort(v.begin(), v.end(), [](const std::string &a, const std::string &b) {
        bool ha = a.find(" nozzle") != std::string::npos, hb = b.find(" nozzle") != std::string::npos;
        if (!ha || !hb) {
            if (ha != hb) return ha < hb;
            return a < b;
        }
        float x = sort_nozzle_of(a), y = sort_nozzle_of(b);
        if (x == y) return a < b;
        float dx = (float)std::abs((double)x - 0.4), dy = (float)std::abs((double)y - 0.4);
        if (dx == dy) return x < y;
        return dx < dy;
    });
}
static std::string byte_prefix(const std::string &name) {
    size_t i = name.find('@');
    if (i == std::string::npos) return name;
    return i == 0 ? name : name.substr(0, i - 1);
}
static bool filter_nozzle_ok(const std::string &printer) {
    std::string n = get_printer_nozzle_diameter(printer);
    static const std::set<std::string> ok = {"0.15","0.2","0.25","0.3","0.35","0.4","0.5","0.6","0.75","0.8","1.0","1.2","1.75"};
    return ok.count(n) != 0;
}

struct ProbeFilaments : PresetCollection {
    using PresetCollection::PresetCollection;
    void refresh() { update_map_alias_to_profile_name(); }
};
static Json probe_clone(const Json &input) {
    char tmpl[] = "/tmp/create-presets-clone-XXXXXX";
    char *dir = mkdtemp(tmpl);
    if (!dir) throw std::runtime_error("mkdtemp failed");
    std::string root(dir);
    std::filesystem::create_directories(root + "/filament");
    auto collection = std::make_unique<ProbeFilaments>(Preset::TYPE_FILAMENT, Preset::filament_options(),
        static_cast<const PrintRegionConfig &>(FullPrintConfig::defaults()), "Default Filament");
    int serial = 0;
    for (const Json &item : input.at("presets")) {
        const std::string name = item.at("name").get<std::string>();
        std::string path = root + "/filament/" + std::to_string(++serial) + ".json";
        std::ofstream out(path, std::ios::binary);
        out << item.at("config").dump();
        out.close();
        DynamicPrintConfig config;
        std::map<std::string, std::string> kv;
        std::string reason;
        config.load_from_json(path, ForwardCompatibilitySubstitutionRule::Enable, kv, reason);
        if (!reason.empty()) throw std::runtime_error("config load failed: " + reason);
        Preset &p = collection->load_preset(path, name, std::move(config), false, Semver());
        p.is_system = item.value("system", false);
        p.is_visible = true;
    }
    collection->refresh();
    Preset *source = collection->find_preset(input.at("source").get<std::string>(), false, true);
    if (!source) return Json{{"error", "source not found"}};
    DynamicPrintConfig dynamic;
    dynamic.set_key_value("filament_vendor", new ConfigOptionStrings({input.at("vendor").get<std::string>()}));
    dynamic.set_key_value("compatible_printers", new ConfigOptionStrings({input.at("printer").get<std::string>()}));
    dynamic.set_key_value("filament_type", new ConfigOptionStrings({input.at("filament_type").get<std::string>()}));
    std::vector<std::string> failures;
    bool ok = collection->clone_presets_for_filament(source, failures, input.at("name").get<std::string>(),
        input.at("filament_id").get<std::string>(), dynamic, input.at("printer").get<std::string>());
    if (!ok) return Json{{"failures", failures}};
    Preset *saved = collection->find_preset(input.at("name").get<std::string>() + " @" + input.at("printer").get<std::string>(), false, true);
    if (!saved) return Json{{"error", "saved not found"}};
    std::ifstream in(saved->file, std::ios::binary);
    std::string text((std::istreambuf_iterator<char>(in)), std::istreambuf_iterator<char>());
    return Json{{"document", Json::parse(text)}};
}


static Json read_json_file_bytes(const std::string &path) {
    std::ifstream in(path, std::ios::binary);
    std::string text((std::istreambuf_iterator<char>(in)), std::istreambuf_iterator<char>());
    if (text.size() >= 3 && (unsigned char)text[0] == 0xef && (unsigned char)text[1] == 0xbb && (unsigned char)text[2] == 0xbf)
        text = text.substr(3);
    return Json::parse(text);
}
struct LoadedSystem {
    Json printers = Json::array();
    Json presets = Json::array();
    Json table = Json::array();
};
static LoadedSystem load_system_profiles(const std::string &data_dir) {
    LoadedSystem out;
    std::filesystem::path root = std::filesystem::path(data_dir) / "system";
    std::vector<std::filesystem::path> indexes;
    for (auto &entry : std::filesystem::directory_iterator(root))
        if (entry.path().extension() == ".json") indexes.push_back(entry.path());
    std::sort(indexes.begin(), indexes.end());
    std::map<std::string, Json> fields;
    std::vector<std::string> filament_names;
    std::vector<std::string> order;
    for (auto &path : indexes) {
        Json index;
        try { index = read_json_file_bytes(path.string()); } catch (...) { continue; }
        if (!index.contains("name")) continue;
        std::string vendor = path.stem().string();
        for (auto &entry : index.value("machine_list", Json::array())) {
            try { Json f = read_json_file_bytes((root / vendor / entry.at("sub_path").get<std::string>()).string());
                if (f.contains("name") && f["name"].is_string() && f["instantiation"].get<std::string>() != "false") out.printers.push_back(f["name"]);
            } catch (...) {}
        }
        for (auto &entry : index.value("filament_list", Json::array())) {
            try { Json f = read_json_file_bytes((root / vendor / entry.at("sub_path").get<std::string>()).string());
                if (!f.contains("name") || !f["name"].is_string()) continue;
                std::string name = f["name"].get<std::string>();
                fields[name] = f; order.push_back(name);
            } catch (...) {}
        }
    }
    auto resolve = [&](const std::string &name, const std::string &key) -> Json {
        std::string current = name;
        for (int depth = 0; depth < 20; ++depth) {
            auto it = fields.find(current);
            if (it == fields.end()) break;
            const Json &f = it->second;
            auto key_it = f.find(key);
            if (key_it != f.end() && !key_it->is_null()) {
                if (!(key_it->is_string() && key_it->get<std::string>().empty())) return *key_it;
                if (key_it->is_array() && !key_it->empty()) return *key_it;
            }
            std::string parent = f.value("inherits", "");
            if (parent.empty() || parent == current) break;
            current = parent;
        }
        return Json();
    };
    int serial = 0;
    std::set<std::string> brands = {"Bambu", "Generic"};
    for (auto &name : order) {
        Json type = resolve(name, "filament_type");
        std::string type_name = !type.is_null() && type.is_array() && !type.empty() ? type[0].get<std::string>() : "";
        if (type_name.empty()) continue;
        Json id = resolve(name, "filament_id");
        std::string fid = !id.is_null() && id.is_string() ? id.get<std::string>() : "";
        if (fid.empty()) fid = "null";
        Json cp = resolve(name, "compatible_printers");
        Json cp_out = cp.is_array() ? cp : Json::array();
        Json vendor = resolve(name, "filament_vendor");
        std::string vendor_name = !vendor.is_null() && vendor.is_array() && !vendor.empty() ? vendor[0].get<std::string>() : "";
        out.presets.push_back({{"name", name}, {"filament_id", fid}, {"filament_type", type_name}, {"compatible_printers", cp_out}, {"installed", true}, {"vendor", vendor_name}, {"system", true}});
        size_t at = name.find('@');
        if (at != std::string::npos) {
            std::string prefix = name.substr(0, at == 0 ? 0 : at - 1);
            out.table.push_back({{"name", prefix}, {"filament_id", fid}});
        }
        (void)serial; (void)brands;
    }
    return out;
}

static Json probe_choices(const Json &input) {
    std::string type = input.at("type").get<std::string>();
    std::set<std::string> visible(input.at("printers").begin(), input.at("printers").end());
    std::vector<std::string> valid;
    for (auto &p : visible) if (filter_nozzle_ok(p)) valid.push_back(p);
    std::vector<Json> entries;
    for (auto &p : input.at("presets")) entries.push_back(p);
    // upstream set iteration order: unordered-ish; compare sorted printer names via sort reader
    std::map<std::string, std::vector<Json>> groups;
    for (auto &r : entries) {
        std::string id = r.value("filament_id", "");
        if (id.empty() || id == "null") continue;
        if (!r.value("installed", true)) continue;
        if (!r.value("inherits", "").empty()) continue;
        if (r.value("filament_type", "") != type) continue;
        groups[id].push_back(r);
    }
    std::vector<Json> base;
    int suffix = 0;
    std::set<std::string> labels;
    for (auto &[id, recs] : groups) {
        std::set<std::string> names;
        for (auto &r : recs) {
            std::string n = r.at("name").get<std::string>();
            size_t at = n.find(" @");
            names.insert(at == std::string::npos ? n : n.substr(0, at));
        }
        std::vector<std::pair<std::string, std::string>> rows;
        for (auto &r : recs) {
            std::vector<std::string> cp = r.at("compatible_printers").get<std::vector<std::string>>();
            std::vector<std::string> ps;
            if (cp.empty()) ps = valid;
            else for (auto &p : cp) if (visible.count(p) && filter_nozzle_ok(p)) ps.push_back(p);
            for (auto &p : ps) rows.emplace_back(p, r.at("name").get<std::string>());
        }
        std::vector<std::string> order;
        for (auto &row : rows) order.push_back(row.first);
        sort_printers_cpp(order);
        std::stable_sort(rows.begin(), rows.end(), [&](const std::pair<std::string, std::string> &a, const std::pair<std::string, std::string> &b) {
            return std::find(order.begin(), order.end(), a.first) < std::find(order.begin(), order.end(), b.first);
        });
        for (std::string label : names) {
            if (!labels.insert(label).second) { suffix++; label += "_" + std::to_string(suffix); labels.insert(label); }
            Json pj = Json::array();
            for (auto &row : rows) pj.push_back({{"printer", row.first}, {"preset", row.second}});
            base.push_back({{"label", label}, {"filament_id", id}, {"printers", pj}});
        }
    }
    std::sort(base.begin(), base.end(), [](const Json &a, const Json &b) {
        std::string la = a["label"].get<std::string>(), lb = b["label"].get<std::string>();
        std::transform(la.begin(), la.end(), la.begin(), ::tolower);
        std::transform(lb.begin(), lb.end(), lb.begin(), ::tolower);
        if (la != lb) return la < lb;
        return a["label"].get<std::string>() < b["label"].get<std::string>();
    });
    std::map<std::string, std::set<std::string>> by;
    for (auto &r : entries) {
        std::string id = r.value("filament_id", "");
        if (id.empty() || id == "null" || !r.value("installed", true)) continue;
        std::string inh = r.value("inherits", "");
        std::string own = r.value("filament_type", "");
        std::string t = own;
        if (!inh.empty()) {
            for (auto &o : entries) if (o.value("name", "") == inh) { t = o.value("filament_type", ""); break; }
        }
        if (t != type) continue;
        std::vector<std::string> cp = r.at("compatible_printers").get<std::vector<std::string>>();
        std::vector<std::string> ps;
        if (cp.empty()) ps = valid;
        else for (auto &p : cp) if (visible.count(p) && filter_nozzle_ok(p)) ps.push_back(p);
        for (auto &p : ps) by[p].insert(r.at("name").get<std::string>());
    }
    std::vector<std::string> pnames;
    for (auto &[p, _] : by) pnames.push_back(p);
    sort_printers_cpp(pnames);
    Json out_by = Json::array();
    for (auto &p : pnames) {
        Json arr = Json::array();
        for (auto &n : by[p]) arr.push_back(n);
        out_by.push_back({{"printer", p}, {"presets", arr}});
    }
    return {{"base", base}, {"by_printer", out_by}};
}
static std::string probe_id_one(const Json &input, const std::string &name, const std::string &timestamp) {
    std::map<std::string, std::set<std::string>> ids;
    for (auto &r : input.at("table")) {
        std::string id = r.value("filament_id", "");
        if (id != "null") ids[id].insert(r.value("name", ""));
    }
    for (auto &r : input.value("presets", Json::array())) {
        std::string id = r.value("filament_id", "");
        if (id != "null") ids[id].insert(byte_prefix(r.value("name", "")));
    }
    for (auto &[id, names] : ids) if (names.count(name)) return id;
    std::string id = "P" + calculate_md5(name).substr(0, 7);
    while (ids.count(id) && !ids[id].count(name)) {
        id = "P" + calculate_md5(name + timestamp).substr(0, 7);
        if (timestamp.empty()) break;
    }
    return id;
}
static Json probe_id(const Json &input) {
    std::string timestamp = input.value("timestamp", "");
    if (input.contains("names")) {
        Json out = Json::array();
        for (auto &n : input.at("names")) out.push_back(probe_id_one(input, n.get<std::string>(), timestamp));
        return out;
    }
    return probe_id_one(input, input.at("name").get<std::string>(), timestamp);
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
            {"md5", calculate_md5(name)},
            {"filament_name", get_filament_name(preset_at)},
            {"machine_name", get_machine_name(preset_at)},
            {"vendor_name", get_vendor_name(name)},
            {"nozzle", get_printer_nozzle_diameter("Acme M 0.6 nozzle")},
        };
    } else if (input.at("command") == "suite") {
        LoadedSystem system = load_system_profiles(input.at("data_dir").get<std::string>());
        Json choices = Json::object();
        for (auto &type : input.at("types")) {
            Json q = {{"type", type}, {"printers", system.printers}, {"presets", system.presets}};
            choices[type.get<std::string>()] = probe_choices(q);
        }
        Json ids = Json::array();
        Json id_input = {{"table", system.table}, {"presets", system.presets}, {"names", input.at("names")}};
        ids = probe_id(id_input);
        output = {{"choices", choices}, {"ids", ids}};
    } else if (input.at("command") == "choices") {
        output = probe_choices(input);
    } else if (input.at("command") == "id") {
        output = probe_id(input);
    } else if (input.at("command") == "clone") {
        output = probe_clone(input);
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
