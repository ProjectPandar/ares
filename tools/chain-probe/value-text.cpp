#include "wx/numformatter.h"
#include "ConfigValueFormatter.hpp"
#include "I18N.hpp"
#include "libslic3r/PrintConfig.hpp"
#include <nlohmann/json.hpp>
#include <algorithm>
#include <iostream>
#include <string>
#include <vector>
using json = nlohmann::json;
using namespace Slic3r;
using namespace Slic3r::GUI;

namespace Slic3r { namespace GUI {
static bool is_decimal_separator_point() { return true; }
#include "field_helpers.inc"
}}

static bool g_label_bbl = true;
namespace Slic3r { namespace GUI {
struct Preset {
    enum Type { TYPE_PRINT = 0, TYPE_FILAMENT = 1, TYPE_PRINTER = 2, TYPE_SLA_PRINT = 3, TYPE_SLA_MATERIAL = 4, TYPE_COUNT = 5 };
    static std::string get_iot_type_string(int type) {
        if (type == TYPE_PRINT) return "print";
        if (type == TYPE_FILAMENT) return "filament";
        return "printer";
    }
};
struct Tab {
    static wxString translate_category(const wxString& title, int) {
        if (title.s == "Extruder 1") return wxString(g_label_bbl ? "Left Extruder" : "Extruder 1");
        if (title.s == "Extruder 2") return wxString(g_label_bbl ? "Right Extruder" : "Extruder 2");
        return title;
    }
};
struct SearchOptionStub { wxString category, category_local, group_local, label_local; };
namespace Search { using Option = SearchOptionStub; }
struct PresetItem { int type; std::string opt_key; wxString category, group, label, old_value, new_value; bool has_icon = false; int extruder_id = 0; };
struct LabelIndex {
    std::map<std::string, SearchOptionStub> options;
    mutable SearchOptionStub resolved;
    const SearchOptionStub& get_option(const std::string& key, int type, int& variant_index) const {
        variant_index = -1;
        const auto hash = key.find('#');
        if (hash == std::string::npos) return options.at(key);
        const int raw = std::atoi(key.c_str() + hash + 1);
        const std::string base = key.substr(0, hash);
        const bool has_mode = type == Preset::TYPE_PRINTER && printer_options_with_variant_2.count(base) > 0;
        const bool has_variant =
            (type == Preset::TYPE_PRINT && print_options_with_variant.count(base) > 0) ||
            (type == Preset::TYPE_FILAMENT && filament_options_with_variant.count(base) > 0) ||
            (type == Preset::TYPE_PRINTER &&
             (printer_options_with_variant_1.count(base) > 0 || has_mode));
        const auto& base_option = options.at(base);
        if (!has_variant) {
            resolved = base_option;
            if (resolved.category.s.rfind("Extruder", 0) == 0) {
                wxString raw_category = wxString::Format("Extruder %d", raw + 1);
                resolved.category = raw_category;
                resolved.category_local = Tab::translate_category(raw_category, Preset::TYPE_PRINTER);
            }
            return resolved;
        }
        variant_index = raw;
        resolved = base_option;
        return resolved;
    }
};
}}
static DynamicPrintConfig defaults_dynamic() {
    static const DynamicPrintConfig base = []() {
        DynamicPrintConfig config = DynamicPrintConfig::full_print_config();
        for (const auto& kv : print_config_def.options) {
            if (!config.has(kv.first))
                config.set_key_value(kv.first, kv.second.create_default_option());
        }
        return config;
    }();
    return base;
}

static bool is_vector_type(ConfigOptionType type) {
    switch (type) {
        case coInts: case coBools:
        case coPercents: case coFloats:
        case coStrings: case coFloatsOrPercents:
        case coEnums: case coPoints: case coIntsGroups:
            return true;
        default: return false;
    }
}

static json raw_value(const DynamicPrintConfig& config, const std::string& key, bool vector) {
    const ConfigOption* option = config.option(key);
    if (!option) return nullptr;
    if (vector) {
        const auto* v = dynamic_cast<const ConfigOptionVectorBase*>(option);
        if (!v) return json::array();
        return json(v->vserialize());
    }
    if (option->is_nil()) return nullptr;
    if (const auto* string = dynamic_cast<const ConfigOptionString*>(option)) return string->value;
    return option->serialize();
}

static std::string alternate_token(const ConfigOptionDef& def) {
    const std::string default_token = def.default_value ? def.default_value->serialize() : "";
    switch (def.type) {
        case coInt: return std::to_string(default_token.empty() ? 42 : std::stoi(default_token) + 7);
        case coInts: case coIntsGroups: return "7,9";
        case coBool: return default_token == "1" || default_token == "true" ? "0" : "1";
        case coBools: return "1,0";
        case coPercent: return "12.345678%";
        case coPercents: return "12.345678%,23.5%";
        case coFloat: return "1.2345678";
        case coFloats: return "1.2345678,2.5";
        case coString: return "changed value";
        case coStrings: return def.gui_flags == "serialized" ? "a;b;" : "changed,second";
        case coFloatOrPercent: return "12.345678%";
        case coFloatsOrPercents: return "12.345678%,nil";
        case coEnum: case coEnums: {
            for (const auto& value : def.enum_values)
                if (value != default_token) return value;
            if (!def.enum_values.empty()) return def.enum_values.front();
            return default_token.empty() ? "changed" : default_token + "x";
        }
        case coPoint: return "1.2345678,2.5";
        case coPoints: return "1.5x2.5,3.25x4.75";
        default: return default_token.empty() ? "changed" : default_token + "x";
    }
}

static void emit_row(const std::string& key, const DynamicPrintConfig& old_cfg, const DynamicPrintConfig& new_cfg, const ConfigOptionDef& def, bool vector) {
    json out = {
        {"key", key},
        {"old_raw", raw_value(old_cfg, def.opt_key, vector)},
        {"new_raw", raw_value(new_cfg, def.opt_key, vector)},
        {"old_text", get_string_value(key, old_cfg).s},
        {"new_text", get_string_value(key, new_cfg).s},
    };
    std::cout << out.dump() << "\n";
}

static void emit_all() {
    for (const auto& kv : print_config_def.options) {
        const ConfigOptionDef& def = kv.second;
        const std::string& key = kv.first;
        bool vector = is_vector_type(def.type);
        DynamicPrintConfig old_cfg = defaults_dynamic();
        DynamicPrintConfig new_cfg = defaults_dynamic();
        try {
            new_cfg.set_deserialize_strict(key, alternate_token(def));
        } catch (...) {
            continue;
        }
        emit_row(key, old_cfg, new_cfg, def, vector);
        if (vector) {
            emit_row(key + "#0", old_cfg, new_cfg, def, vector);
            emit_row(key + "#99", old_cfg, new_cfg, def, vector);
            DynamicPrintConfig empty_cfg = defaults_dynamic();
            try {
                empty_cfg.set_deserialize_strict(key, "");
                emit_row(key, old_cfg, empty_cfg, def, vector);
            } catch (...) {}
            if (def.nullable) {
                DynamicPrintConfig nil_cfg = defaults_dynamic();
                try {
                    nil_cfg.set_deserialize_strict(key, vector ? "nil,nil" : "nil");
                    emit_row(key, old_cfg, nil_cfg, def, vector);
                    emit_row(key + "#0", old_cfg, nil_cfg, def, vector);
                } catch (...) {}
            }
        } else if (def.nullable) {
            DynamicPrintConfig nil_cfg = defaults_dynamic();
            try {
                nil_cfg.set_deserialize_strict(key, "nil");
                emit_row(key, old_cfg, nil_cfg, def, vector);
            } catch (...) {}
        }
    }
}

static json run_label(const json& in) {
    g_label_bbl = in.value("bbl", true);
    int type = Preset::TYPE_PRINT;
    const std::string kind = in.value("type", "process");
    if (kind == "filament") type = Preset::TYPE_FILAMENT;
    else if (kind == "printer" || kind == "machine") type = Preset::TYPE_PRINTER;
    const bool multiple_extruders = in.value("multiple_extruders", false);
    const std::string key = in.value("key", "");
    std::vector<std::string> dirty_options = in.value("dirty_options", std::vector<std::string>{key});
    DynamicPrintConfig new_config = defaults_dynamic();
    DynamicPrintConfig old_config = defaults_dynamic();
    auto value_clips = [](const wxString&) { return false; };
    if (in.contains("config")) {
        for (auto it = in["config"].begin(); it != in["config"].end(); ++it) {
            if (!it.value().is_array()) continue;
            if (auto* strings = dynamic_cast<ConfigOptionStrings*>(new_config.option(it.key()))) {
                strings->values.clear();
                for (const auto& value : it.value()) strings->values.push_back(value.is_string() ? value.get<std::string>() : value.dump());
            } else if (auto* ints = dynamic_cast<ConfigOptionInts*>(new_config.option(it.key()))) {
                ints->values.clear();
                for (const auto& value : it.value()) ints->values.push_back(value.is_number_integer() ? value.get<int>() : std::stoi(value.get<std::string>()));
            }
        }
    }
    LabelIndex index;
    const auto option = in.at("option");
    index.options[get_pure_opt_key(key)] = SearchOptionStub{
        wxString(option.value("category", "")),
        wxString(option.value("category", "")),
        wxString(option.value("group", "")),
        wxString(option.value("label", "")),
    };
    std::vector<PresetItem> m_presetitems;
    {
#include "label_rule.inc"
        for (const auto& pi : m_presetitems) {
            if (pi.opt_key != key) continue;
            return json{{"category", pi.category.s}, {"group", pi.group.s}, {"label", pi.label.s}};
        }
    }
    return json{{"category", ""}, {"group", ""}, {"label", ""}};
}

int main() {
    std::ios::sync_with_stdio(false);
    std::string line;
    while (std::getline(std::cin, line)) {
        if (line.find_first_not_of(" \t\r\n") == std::string::npos) continue;
        try {
            json in = json::parse(line);
            if (in.value("mode", "") == "all") { emit_all(); continue; }
            if (in.value("mode", "") == "label") { std::cout << run_label(in).dump() << "\n"; continue; }
        } catch (const std::exception& e) {
            std::cout << json({{"error", e.what()}}).dump() << "\n";
        }
    }
    return 0;
}

// Link stubs for libslic3r symbols outside the value formatter.
#include "libslic3r/GCode/Thumbnails.hpp"
#include <string>
namespace Slic3r { namespace I18N { using translate_fn_type = std::string (*)(const char*); translate_fn_type translate_fn = nullptr; } }
namespace Slic3r::GCodeThumbnails {
std::string get_error_string(const ThumbnailErrors&) { return std::string(); }
std::pair<GCodeThumbnailDefinitionsList, ThumbnailErrors> make_and_check_thumbnail_list(const std::string&, const std::string_view) { return {}; }
}
