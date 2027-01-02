// Custom G-code placeholder oracle: the pinned PrintConfig definitions and
// custom_gcode_specific_placeholders() map, printed as JSON.
#include "libslic3r/PrintConfig.hpp"
#include <nlohmann/json.hpp>
#include <iostream>

using namespace Slic3r;
using Json = nlohmann::json;

static const char *type_name(ConfigOptionType type)
{
    switch (type) {
    case coNone: return "coNone";
    case coFloat: return "coFloat";
    case coFloats: return "coFloats";
    case coInt: return "coInt";
    case coInts: return "coInts";
    case coString: return "coString";
    case coStrings: return "coStrings";
    case coPercent: return "coPercent";
    case coPercents: return "coPercents";
    case coFloatOrPercent: return "coFloatOrPercent";
    case coFloatsOrPercents: return "coFloatsOrPercents";
    case coPoint: return "coPoint";
    case coPoints: return "coPoints";
    case coPoint3: return "coPoint3";
    case coBool: return "coBool";
    case coBools: return "coBools";
    case coEnum: return "coEnum";
    case coEnums: return "coEnums";
    case coPointsGroups: return "coPointsGroups";
    case coIntsGroups: return "coIntsGroups";
    }
    return "coNone";
}

static Json definitions(const ConfigDef &config)
{
    Json out = Json::array();
    for (const auto &[key, def] : config.options) {
        out.push_back({
            {"key", key},
            {"type", type_name(def.type)},
            {"label", def.label},
            {"full_label", def.full_label},
            {"tooltip", def.tooltip},
        });
    }
    return out;
}

int main()
{
    Json out;
    out["specific_placeholders"] = Json::object();
    for (const auto &[key, keys] : custom_gcode_specific_placeholders())
        out["specific_placeholders"][key] = keys;
    out["specific_definitions"] = definitions(custom_gcode_specific_config_def);
    out["ro_slicing_states"] = definitions(ReadOnlySlicingStatesConfigDef());
    out["rw_slicing_states"] = definitions(ReadWriteSlicingStatesConfigDef());
    out["other_slicing_states"] = definitions(OtherSlicingStatesConfigDef());
    out["print_statistics"] = definitions(PrintStatisticsConfigDef());
    out["objects_info"] = definitions(ObjectsInfoConfigDef());
    out["dimensions"] = definitions(DimensionsConfigDef());
    out["temperatures"] = definitions(TemperaturesConfigDef());
    out["timestamps"] = definitions(TimestampsConfigDef());
    out["other_presets"] = definitions(OtherPresetsConfigDef());
    std::cout << out.dump(2) << "\n";
    return 0;
}
