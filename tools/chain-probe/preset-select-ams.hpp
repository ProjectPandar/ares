#ifndef ARES_PRESET_SELECT_AMS_PROBE_HPP
#define ARES_PRESET_SELECT_AMS_PROBE_HPP

#include "libslic3r/AppConfig.hpp"
#include "libslic3r/PresetBundle.hpp"
#include "nlohmann/json.hpp"
#include <charconv>
#include <initializer_list>
#include <map>
#include <stdexcept>
#include <string>
#include <type_traits>
#include <utility>
#include <vector>

namespace Slic3r::PresetSelectProbe {
// This header is also compiled into libslic3r, which the patch has include it from
// src/libslic3r/Preset.cpp, and wx's generated setup.h is not on that target's include path.
// The spelling therefore arrives from the application translation unit, which already compiles
// against wx (OrcaSlicer.cpp:127-128), through PresetSelectColourWitness.hpp.
inline std::string (*colour_spelling)(const std::string &) = nullptr;

using Json = nlohmann::json;

inline int ams_numeric_key(const std::string &key)
{
    int number;
    const auto end = key.data() + key.size();
    const auto parsed = std::from_chars(key.data(), end, number);
    if (parsed.ec != std::errc{} || parsed.ptr != end || key != std::to_string(number))
        throw std::runtime_error("expected a signed integer key: " + key);
    return number;
}

// Use typed options rather than the text codec so empty and ragged vectors survive intact.
template<class Visitor>
void ams_project_vectors(Visitor visit)
{
    visit(ConfigOptionStrings{}, {"filament_colour", "filament_multi_colour", "filament_colour_type"}, false);
    visit(ConfigOptionInts{}, {"filament_map", "filament_nozzle_map", "filament_volume_map"}, false);
    visit(ConfigOptionFloats{}, {"flush_multiplier", "flush_volumes_vector", "flush_volumes_matrix"}, false);
    visit(ConfigOptionStrings{}, {"filament_mixed_components", "filament_mixed_sublayer_ratios",
                                  "filament_mixed_gradient_range", "filament_mixed_gradient_curve"}, true);
    visit(ConfigOptionBools{}, {"filament_is_mixed", "filament_mixed_gradient", "filament_mixed_gradient_per_part"}, true);
}

inline void seed_ams_state(PresetBundle &presets, const Json &state)
{
    presets.filament_presets = state.at("filaments").get<std::vector<std::string>>();
    ams_project_vectors([&](auto option, std::initializer_list<const char *> keys, bool optional) {
        using Option = decltype(option);
        for (const char *key : keys) {
            if (optional && !state.contains(key)) {
                presets.project_config.erase(key);
                continue;
            }
            const auto &values = state.at(key);
            if constexpr (std::is_same_v<Option, ConfigOptionBools>) {
                const auto flags = values.get<std::vector<bool>>();
                option.values.assign(flags.begin(), flags.end());
            } else {
                option.values = values.get<decltype(option.values)>();
            }
            presets.project_config.set_key_value(key, option.clone());
        }
    });
    auto &process = presets.prints.get_edited_preset().config;
    for (const char *key : {"support_filament", "support_interface_filament"})
        process.option<ConfigOptionInt>(key)->value = state.at(key).get<int>();
}

inline Json capture_ams_state(const PresetBundle &presets)
{
    Json state = {{"filaments", presets.filament_presets}};
    ams_project_vectors([&](auto type, std::initializer_list<const char *> keys, bool) {
        using Option = decltype(type);
        for (const char *key : keys) {
            const auto *option = presets.project_config.option<Option>(key);
            if (!option)
                continue;
            if constexpr (std::is_same_v<Option, ConfigOptionBools>)
                state[key] = std::vector<bool>(option->values.begin(), option->values.end());
            else
                state[key] = option->values;
        }
    });
    const auto &process = presets.prints.get_edited_preset().config;
    for (const char *key : {"support_filament", "support_interface_filament"})
        state[key] = process.opt_int(key);
    return state;
}

inline DynamicPrintConfig ams_tray_config(const Json &tray)
{
    // The GUI tray builder stores scalar tray metadata as single-element vectors.
    DynamicPrintConfig cfg;
    for (const char *key : {"filament_id", "tag_uid", "ams_id", "slot_id", "filament_type", "tray_name",
                            "filament_colour", "filament_colour_type"})
        cfg.set_key_value(key, new ConfigOptionStrings{tray.at(key).get<std::string>()});
    for (const char *key : {"filament_exist", "filament_slot_placeholder", "filament_is_support"})
        cfg.set_key_value(key, new ConfigOptionBools(1, tray.at(key).get<bool>()));
    cfg.set_key_value("filament_multi_colour", new ConfigOptionStrings(tray.at("filament_multi_colour").get<std::vector<std::string>>()));
    if (tray.contains("filament_changed"))
        cfg.set_key_value("filament_changed", new ConfigOptionBool(tray.at("filament_changed").get<bool>()));
    return cfg;
}

inline const char *ams_notice_code(const std::string &message)
{
    if (message == "The filament may not be compatible with the current machine settings. Generic filament presets will be used.")
        return "incompatible_generic";
    if (message == "The filament model is unknown. Generic filament presets will be used.")
        return "unknown_generic";
    if (message == "The filament model is unknown. Still using the previous filament preset.")
        return "unknown_previous";
    if (message == "The filament may not be compatible with the current machine settings. A random filament preset will be used.")
        return "incompatible_random";
    if (message == "The filament model is unknown. A random filament preset will be used.")
        return "unknown_random";
    throw std::runtime_error("unexpected AMS sync notice: " + message);
}

inline Json ams_install_snapshot(const PresetBundle &presets, const AppConfig &app)
{
    Json installed = Json::array();
    for (const auto &[name, value] : app.get_section(AppConfig::SECTION_FILAMENTS))
        if (!value.empty())
            installed.push_back(name);
    Json visibility = Json::object();
    for (const Preset &preset : presets.filaments.get_presets())
        if (preset.is_system)
            visibility[preset.name] = preset.is_visible;
    return {{"installed_filaments", installed}, {"system_visibility", visibility}};
}

inline Json observe_ams_sync(const Json &fixture)
{
    AppConfig app;
    PresetBundle presets;
    std::string errors;
    presets.load_presets(app, ForwardCompatibilitySubstitutionRule::Disable,
                         PresetBundle::PresetPreferences(), &errors, true);
    if (!errors.empty())
        throw std::runtime_error(errors);

    // Select the fixture's active presets, without startup's default-material additions.
    const auto printer_name = fixture.at("printer").get<std::string>();
    const auto process_name = fixture.at("process").get<std::string>();
    Preset *printer = presets.printers.find_preset(printer_name, false, true);
    if (!printer)
        throw std::runtime_error("unknown AMS fixture printer: " + printer_name);
    printer->is_visible = true;
    presets.printers.select_preset_by_name(printer_name, true);
    presets.prints.select_preset_by_name(process_name, true);
    if (presets.printers.get_selected_preset().name != printer_name ||
        presets.prints.get_selected_preset().name != process_name)
        throw std::runtime_error("cannot select the AMS fixture printer/process");
    std::map<std::string, std::string> installed;
    for (const auto &name : fixture.at("installed_filaments"))
        installed.emplace(name.get<std::string>(), "true");
    app.set_section(AppConfig::SECTION_FILAMENTS, installed);
    for (Preset &preset : presets.filaments)
        preset.set_visible_from_appconfig(app);
    presets.update_compatible(PresetSelectCompatibleType::Never, PresetSelectCompatibleType::Never);
    // The project's own values as the pinned build loads them, captured before the fixture's
    // state is seeded so a caller never has to hardcode a project-side default.
    Json loaded_state = capture_ams_state(presets);
    seed_ams_state(presets, fixture.at("state"));

    const auto &trays = fixture.at("trays");
    if (!trays.is_object())
        throw std::runtime_error("AMS trays must be keyed by tray number");
    std::map<std::string, int> key_by_tag;
    for (const auto &[key, tray] : trays.items()) {
        const int number = ams_numeric_key(key);
        if (!key_by_tag.emplace(tray.at("tag_uid").get<std::string>(), number).second)
            throw std::runtime_error("AMS fixture tag_uid must be unique");
        presets.filament_ams_list.emplace(number, ams_tray_config(tray));
    }
    const auto &mode = fixture.at("mode");
    const auto kind = mode.at("kind").get<std::string>();
    const bool colour_only = kind == "colour_only";
    const bool mapped = kind == "mapped";
    if (kind != "overwrite" && !mapped && !colour_only)
        throw std::runtime_error("unknown AMS sync mode: " + kind);
    const bool use_map = mapped || (colour_only && mode.contains("mapping") && !mode.at("mapping").is_null());
    const bool append = mapped && mode.at("append_unmapped").get<bool>();
    std::map<int, AMSMapInfo> mapping;
    if (use_map) {
        const auto &refs = mode.at("mapping");
        if (!refs.is_object())
            throw std::runtime_error("AMS mapping must be keyed by project slot");
        for (const auto &[key, ref] : refs.items())
            mapping.emplace(ams_numeric_key(key), AMSMapInfo{ref.at("ams_id").get<std::string>(), ref.at("slot_id").get<std::string>()});
    }

    // Plater.cpp:6120 spells the tray colour with wx, as into_u8(wxColour("#" + tray.color)
    // .GetAsString(wxC2S_HTML_SYNTAX)), and :6122 takes the type straight from tray.ctype. The GUI
    // builder runs before the sync, and this action receives an already-built tray map, so a
    // request may ask the pinned build for that spelling instead of asserting it from outside.
    // ToUTF8 into std::string is into_u8's conversion without the GUI header.
    Json colour_witness = Json::array();
    if (fixture.contains("colour_witness")) {
        if (!colour_spelling)
            throw std::runtime_error("colour witness needs the application build");
        for (const auto &colour : fixture.at("colour_witness"))
            colour_witness.push_back(colour_spelling(colour.get<std::string>()));
    }

    Json result = {{"before_install", ams_install_snapshot(presets, app)}};
    std::vector<std::pair<DynamicPrintConfig *, std::string>> unknowns;
    MergeFilamentInfo merge;
    // Fixtures must avoid layouts for which the Native sync would index out of bounds.
    const auto count = presets.sync_ams_list(unknowns, use_map, mapping, append, merge, colour_only);
    result["sync_count"] = count;
    result["state"] = capture_ams_state(presets);
    result["same_tray_slot_groups"] = merge.merges;
    result["mapping"] = use_map ? Json::object() : Json(nullptr);
    for (const auto &[slot, ref] : mapping)
        result["mapping"][std::to_string(slot)] = {{"ams_id", ref.ams_id}, {"slot_id", ref.slot_id}};
    result["notices"] = Json::array();
    for (const auto &[tray, message] : unknowns)
        result["notices"].push_back({{"tray_key", key_by_tag.at(tray->opt_string("tag_uid", 0u))},
                                     {"code", ams_notice_code(message)}, {"message", message}});
    result["extruder_tray_keys"] = Json::array();
    for (const auto &group : presets.get_extruder_filament_info()) {
        Json keys = Json::array();
        for (const auto &tray : group)
            keys.push_back(key_by_tag.at(tray.opt_string("tag_uid", 0u)));
        result["extruder_tray_keys"].push_back(std::move(keys));
    }
    if (count != 0 && !colour_only)
        presets.install_slot_filaments(app);
    result["after_install"] = ams_install_snapshot(presets, app);
    result["colour_witness"] = std::move(colour_witness);
    result["loaded_state"] = std::move(loaded_state);
    return result;
}
} // namespace Slic3r::PresetSelectProbe
#endif
