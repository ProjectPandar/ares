// Prints the original FilamentBitmapUtils.cpp mixed-gradient ramp. The functions below
// are cut with `sed -n '193,284p' OrcaSlicer/src/slic3r/GUI/FilamentBitmapUtils.cpp`
// from the 2.5.5 pin; the small wxColour/wxString and config shims keep the probe
// standalone while the curve and blend come from libslic3r's FilamentMixer.cpp.
// Build from the repo root with the Nix include paths used by mixed-gradient-reference.cpp
// (boost, eigen, cereal, tbb, plus openssl for Utils.hpp), -DBOOST_LOG_DYN_LINK, and:
//   tools/chain-probe/mixed-gradient-ramp.cpp OrcaSlicer/src/libslic3r/FilamentMixer.cpp
//   OrcaSlicer/src/libslic3r/ColorDecomposeRecipe.cpp -lboost_log -lboost_thread
//   -lboost_filesystem -pthread -Wl,--gc-sections -o <output>

#include "libslic3r/FilamentMixer.hpp"
#include "libslic3r/LocalesUtils.hpp"

#include <algorithm>
#include <cmath>
#include <cstdarg>
#include <cstdio>
#include <map>
#include <string>
#include <vector>

struct wxString {
    std::string value;
    wxString() = default;
    wxString(const char *s) : value(s ? s : "") {}
    static wxString Format(const char *fmt, ...) {
        char buffer[128];
        va_list args;
        va_start(args, fmt);
        std::vsnprintf(buffer, sizeof(buffer), fmt, args);
        va_end(args);
        return wxString(buffer);
    }
    std::string ToStdString() const { return value; }
};

struct wxColour {
    unsigned char r = 0, g = 0, b = 0;
    bool ok = false;
    wxColour() = default;
    wxColour(unsigned char red, unsigned char green, unsigned char blue) : r(red), g(green), b(blue), ok(true) {}
    wxColour(const std::string &hex) { parse(hex); }
    wxColour(const char *hex) { parse(hex ? std::string(hex) : std::string()); }
    void parse(const std::string &hex) {
        if (hex.size() < 7 || hex[0] != '#') return;
        unsigned int red = 0, green = 0, blue = 0;
        if (std::sscanf(hex.c_str() + 1, "%02x%02x%02x", &red, &green, &blue) != 3) return;
        r = static_cast<unsigned char>(red);
        g = static_cast<unsigned char>(green);
        b = static_cast<unsigned char>(blue);
        ok = true;
    }
    bool IsOk() const { return ok; }
    unsigned char Red() const { return r; }
    unsigned char Green() const { return g; }
    unsigned char Blue() const { return b; }
};

namespace Slic3r {
struct ConfigOptionBools {
    std::vector<unsigned char> values;
};
struct ConfigOptionStrings {
    std::vector<std::string> values;
};
struct DynamicPrintConfig {
    std::map<std::string, ConfigOptionBools> bools;
    std::map<std::string, ConfigOptionStrings> strings;
    template <typename T> const T *option(const char *key) const;
};
template <> inline const ConfigOptionBools *DynamicPrintConfig::option<ConfigOptionBools>(const char *key) const {
    auto it = bools.find(key);
    return it == bools.end() ? nullptr : &it->second;
}
template <> inline const ConfigOptionStrings *DynamicPrintConfig::option<ConfigOptionStrings>(const char *key) const {
    auto it = strings.find(key);
    return it == strings.end() ? nullptr : &it->second;
}
CNumericLocalesSetter::CNumericLocalesSetter() {}
CNumericLocalesSetter::~CNumericLocalesSetter() {}
const std::string &resources_dir() {
    static const std::string path = "OrcaSlicer/resources";
    return path;
}
} // namespace Slic3r

using namespace Slic3r;

static std::string to_hex(const wxColour& c)
{
    return wxString::Format("#%02X%02X%02X", c.Red(), c.Green(), c.Blue()).ToStdString();
}

wxColour blend_n_colors(const std::vector<wxColour>& cols, const std::vector<double>& weights)
{
    const size_t n = std::min(cols.size(), weights.size());
    std::vector<std::string> hex_colors;
    std::vector<int>         int_weights;
    hex_colors.reserve(n);
    int_weights.reserve(n);
    for (size_t i = 0; i < n; ++i) {
        hex_colors.push_back(to_hex(cols[i]));
        // Scale double weights (e.g. 0.5) to int (5000) for blend_color_multi;
        // only relative magnitude matters.
        int_weights.push_back(static_cast<int>(std::lround(weights[i] * 10000.0)));
    }
    wxColour blended(Slic3r::blend_color_multi(hex_colors, int_weights));
    return blended.IsOk() ? blended : wxColour(128, 128, 128);
}

std::vector<wxColour> sample_gradient_ramp(const wxColour& first,
                                           const wxColour& second,
                                           const Slic3r::GradientCurve& curve,
                                           int steps)
{
    std::vector<wxColour> ramp;
    if (steps <= 0 || curve.points.size() < 2) return ramp;

    ramp.reserve(steps);
    for (int i = 0; i < steps; ++i) {
        const double t  = (steps > 1) ? (i + 0.5) / steps : 0.5;
        const double r1 = Slic3r::sample_gradient_curve(curve, t);
        ramp.push_back(blend_n_colors({first, second}, {r1, 1.0 - r1}));
    }
    return ramp;
}

// Resolve the curve a gradient slot is sampled with, mirroring the slicer's fallback in
// ToolOrdering: a custom curve wins, otherwise a straight line between gradient_range's
// endpoints, otherwise the 0.10 -> 0.90 default.
Slic3r::GradientCurve mixed_gradient_curve(const Slic3r::DynamicPrintConfig& cfg, size_t slot)
{
    const auto* curve_opt = cfg.option<ConfigOptionStrings>("filament_mixed_gradient_curve");
    if (curve_opt && slot < curve_opt->values.size() && !curve_opt->values[slot].empty()) {
        Slic3r::GradientCurve custom = Slic3r::parse_gradient_curve(curve_opt->values[slot]);
        if (custom.points.size() >= 2) return custom;
    }

    double start = kGradientMinRatio, end = kGradientMaxRatio;
    const auto* range_opt = cfg.option<ConfigOptionStrings>("filament_mixed_gradient_range");
    if (range_opt && slot < range_opt->values.size() && !range_opt->values[slot].empty()) {
        CNumericLocalesSetter c_locale_setter;
        float v0 = 0, v1 = 0;
        if (std::sscanf(range_opt->values[slot].c_str(), "%f,%f", &v0, &v1) == 2 &&
            v0 > 0 && v0 < 1.0 && v1 > 0 && v1 < 1.0) {
            start = v0;
            end   = v1;
        }
    }

    Slic3r::GradientCurve curve;
    curve.points = {{0.0, start, NAN, NAN}, {1.0, end, NAN, NAN}};
    return curve;
}

std::vector<wxColour> mixed_gradient_ramp(const Slic3r::DynamicPrintConfig& cfg, size_t slot, int steps)
{
    const auto* is_mixed_opt = cfg.option<ConfigOptionBools>("filament_is_mixed");
    const auto* grad_opt     = cfg.option<ConfigOptionBools>("filament_mixed_gradient");
    const auto* comp_opt     = cfg.option<ConfigOptionStrings>("filament_mixed_components");
    const auto* colour_opt   = cfg.option<ConfigOptionStrings>("filament_colour");
    if (!is_mixed_opt || !grad_opt || !comp_opt || !colour_opt) return {};
    if (slot >= is_mixed_opt->values.size() || !is_mixed_opt->values[slot]) return {};
    if (slot >= grad_opt->values.size() || !grad_opt->values[slot]) return {};
    if (slot >= comp_opt->values.size()) return {};

    // Only two-component slots fade; anything else stays on the plain blended swatch.
    const auto comp_ids = Slic3r::parse_mixed_components(comp_opt->values[slot]);
    if (comp_ids.size() != 2) return {};

    auto component_colour = [&](unsigned int id) {
        wxColour c = (id >= 1 && id <= colour_opt->values.size()) ? wxColour(colour_opt->values[id - 1]) : wxColour();
        return c.IsOk() ? c : wxColour("#D9D9D9");
    };

    // Both gradient_range and the curve express the *first* component's ratio over Z, so
    // the components stay in config order and the curve alone decides which end is which.
    return sample_gradient_ramp(component_colour(comp_ids[0]), component_colour(comp_ids[1]),
                                mixed_gradient_curve(cfg, slot), steps);
}

static DynamicPrintConfig base_config() {
    DynamicPrintConfig cfg;
    cfg.bools["filament_is_mixed"].values = {1};
    cfg.bools["filament_mixed_gradient"].values = {1};
    cfg.strings["filament_mixed_components"].values = {"1,2"};
    cfg.strings["filament_colour"].values = {"#FF0000", "#0000FF"};
    return cfg;
}

static void print_picks(const char *name, const std::vector<wxColour> &ramp) {
    std::printf("%s: [", name);
    if (!ramp.empty()) {
        const size_t picks[] = {0, 1, 7, 15, 31, 32, 47, 55, 62, 63};
        for (size_t i = 0; i < 10; ++i)
            std::printf("%s\"%s\"", i == 0 ? "" : ", ", to_hex(ramp[picks[i]]).c_str());
    }
    std::printf("]\n");
}

int main() {
    auto cfg = base_config();
    print_picks("straight", mixed_gradient_ramp(cfg, 0, 64));

    cfg = base_config();
    cfg.strings["filament_mixed_gradient_range"].values = {"0.2,0.8"};
    print_picks("range", mixed_gradient_ramp(cfg, 0, 64));

    cfg = base_config();
    cfg.strings["filament_mixed_gradient_curve"].values = {"0,0.15|0.25,0.35|0.75,0.75|1,0.85"};
    cfg.strings["filament_mixed_gradient_range"].values = {"0.2,0.8"};
    print_picks("custom", mixed_gradient_ramp(cfg, 0, 64));

    cfg = base_config();
    cfg.strings["filament_colour"].values = {"#FF0000", "not-a-colour"};
    print_picks("invalid", mixed_gradient_ramp(cfg, 0, 64));

    cfg = base_config();
    cfg.strings["filament_mixed_components"].values = {"1,2,3"};
    print_picks("three", mixed_gradient_ramp(cfg, 0, 64));

    cfg = base_config();
    cfg.bools["filament_mixed_gradient"].values = {0};
    print_picks("flat", mixed_gradient_ramp(cfg, 0, 64));
    return 0;
}
