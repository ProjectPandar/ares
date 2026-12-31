#include "libslic3r/PrintConfig.hpp"
#include <nlohmann/json.hpp>
#include <iostream>
#include <string>
using json = nlohmann::json;

static json enum_keys_map(const Slic3r::t_config_enum_values *keys) {
    if (keys == nullptr) return nullptr;
    json out = json::object();
    for (const auto &entry : *keys) out[entry.first] = entry.second;
    return out;
}

int main() {
    std::ios::sync_with_stdio(false);
    std::cin.tie(nullptr);
    for (const auto &kv : Slic3r::print_config_def.options) {
        const Slic3r::ConfigOptionDef &def = kv.second;
        json row = {
            {"key", def.opt_key},
            {"type", static_cast<int>(def.type)},
            {"nullable", def.nullable},
            {"default", def.default_value ? def.default_value->serialize() : std::string()},
            {"label", def.label},
            {"full_label", def.full_label},
            {"category", def.category},
            {"tooltip", def.tooltip},
            {"sidetext", def.sidetext},
            {"ratio_over", def.ratio_over},
            {"enum_values", def.enum_values},
            {"enum_labels", def.enum_labels},
            {"enum_keys_map", enum_keys_map(def.enum_keys_map)},
            {"min", def.min},
            {"max", def.max},
            {"max_literal", def.max_literal},
            {"mode", static_cast<int>(def.mode)},
            {"gui_type", static_cast<int>(def.gui_type)},
            {"gui_flags", def.gui_flags},
            {"multiline", def.multiline},
            {"full_width", def.full_width},
            {"is_code", def.is_code},
            {"readonly", def.readonly},
            {"height", def.height},
            {"width", def.width},
            {"aliases", def.aliases},
            {"shortcut", def.shortcut},
            {"printer_technology", static_cast<int>(def.printer_technology)},
        };
        std::cout << row.dump() << '\n';
    }
    return 0;
}
