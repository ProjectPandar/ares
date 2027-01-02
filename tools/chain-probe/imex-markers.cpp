// Preview IMEX marker plan oracle: the pinned GCodeViewer::resolve_imex_marker_plan
// (GCodeViewer.cpp:1976-2182) and its ImexMarkerPlan struct (GCodeViewer.hpp:250-272),
// cut out of the source by imex-markers.nix. Reads a JSON list of cases from stdin:
// {config (printer options), mode, bed: [min, max]} and writes the plan plus
// compute_imex_zone_layout(...).head_zone_centers for each case.
#include "libslic3r/BoundingBox.hpp"
#include "libslic3r/IMEXHelpers.hpp"
#include "libslic3r/IMEXZones.hpp"
#include "libslic3r/PrintConfig.hpp"
#include "imex_markers_plan.hpp"
#include <nlohmann/json.hpp>
#include <iomanip>
#include <iostream>
#include <map>
#include <string>
#include <vector>

namespace Slic3r { namespace GUI {
#include "imex_markers_fn.inc"
}}

using namespace Slic3r;
using Json = nlohmann::json;

static std::string scalar_token(const Json &v)
{
    if (v.is_string()) return v.get<std::string>();
    if (v.is_boolean()) return v.get<bool>() ? "1" : "0";
    if (v.is_null()) return "nil";
    return v.dump();
}

static DynamicPrintConfig load_printer_config(const Json &input)
{
    DynamicPrintConfig cfg = DynamicPrintConfig::full_print_config();
    if (input.is_object()) {
        for (auto it = input.begin(); it != input.end(); ++it) {
            if (it.value().is_array()) {
                std::string token;
                for (size_t i = 0; i < it.value().size(); ++i) {
                    if (i) token += ",";
                    token += scalar_token(it.value()[i]);
                }
                cfg.set_deserialize_strict(it.key(), token);
            } else if (it.value().is_object()) {
                std::string token;
                for (auto o = it.value().begin(); o != it.value().end(); ++o) {
                    if (!token.empty()) token += ",";
                    token += o.key() + "=" + scalar_token(o.value());
                }
                cfg.set_deserialize_strict(it.key(), token);
            } else {
                cfg.set_deserialize_strict(it.key(), scalar_token(it.value()));
            }
        }
    }
    return cfg;
}

static Json point_json(const Vec2d &v)
{
    return Json::array({v.x(), v.y()});
}

int main()
{
    const Json cases = Json::parse(std::cin);
    std::cout << std::fixed << std::setprecision(9) << "[";
    bool first_case = true;
    for (const Json &input : cases) {
        const DynamicPrintConfig printer_cfg = load_printer_config(input.at("config"));
        const std::string mode = input.at("mode").get<std::string>();
        const Json &bed = input.at("bed");
        const BoundingBoxf bed_extents(Vec2d(bed.at(0).at(0).get<double>(), bed.at(0).at(1).get<double>()),
                                       Vec2d(bed.at(1).at(0).get<double>(), bed.at(1).at(1).get<double>()));
        const GUI::GCodeViewer::ImexMarkerPlan plan =
            GUI::GCodeViewer::resolve_imex_marker_plan(printer_cfg, mode, bed_extents);
        const ImexZoneLayout zone_layout =
            compute_imex_zone_layout(printer_cfg, mode, std::string(), bed_extents);

        std::cout << (first_case ? "" : ",") << "\n  {\"plan\":{\"carriages\":[";
        for (size_t i = 0; i < plan.carriages.size(); ++i) {
            const auto &c = plan.carriages[i];
            std::cout << (i ? "," : "")
                      << "{\"phys_head\":" << c.phys_head
                      << ",\"mirror_x\":" << (c.mirror_x ? "true" : "false")
                      << ",\"mirror_y\":" << (c.mirror_y ? "true" : "false")
                      << ",\"x_term\":" << c.x_term
                      << ",\"y_term\":" << c.y_term
                      << ",\"box_offset_x\":" << c.box_offset_x
                      << ",\"box_offset_y\":" << c.box_offset_y << "}";
        }
        std::cout << "],\"pri_head\":" << plan.pri_head
                  << ",\"pri_box_offset_x\":" << plan.pri_box_offset_x
                  << ",\"pri_box_offset_y\":" << plan.pri_box_offset_y
                  << ",\"box_wx\":" << plan.box_wx
                  << ",\"box_wy\":" << plan.box_wy << "},\"head_zone_centers\":{";
        bool first_center = true;
        for (const auto &[head, center] : zone_layout.head_zone_centers) {
            std::cout << (first_center ? "" : ",") << "\"" << head << "\":" << point_json(center);
            first_center = false;
        }
        std::cout << "}}";
        first_case = false;
    }
    std::cout << "\n]\n";
    return 0;
}
