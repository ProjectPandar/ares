// Oracle for `EncodedFilament.cpp`'s FilamentColorCodeQuery over the pinned
// 2.5.5 checkout. Compiles the original source with stubbed app/config hooks;
// prints the per-id colour maps in FilamentColor2CodeMap order.
#include "EncodedFilament.hpp"
#include "GUI_App.hpp"
#include "libslic3r/Utils.hpp"
#include "slic3r/Utils/BBLPrinterAgent.hpp"
#include "FilamentBitmapUtils.hpp"
#include <wx/string.h>
#include <wx/bitmap.h>
#include <wx/dcmemory.h>
#include <wx/dcgraph.h>
#include <wx/debug.h>
#include <wx/image.h>
#include <wx/app.h>
#include <wx/init.h>
#include <wx/settings.h>
#include <algorithm>
#include <memory>
#include <algorithm>
#include <cstdio>
#include <fstream>
#include <iostream>
#include <map>
#include <memory>
#include <nlohmann/json.hpp>
#include <set>
#include <string>
#include <vector>

using json = nlohmann::ordered_json;

static std::string g_resources_dir;
static std::string g_bambu_ids_path;
static std::map<std::string, std::string> g_bambu_ids;

namespace Slic3r::GUI {
ProbeApp &wxGetApp() {
    static ProbeApp app;
    return app;
}
}

std::string data_dir() { return "/nonexistent-ares-probe-data"; }
std::string resources_dir() { return g_resources_dir; }
std::string Slic3r::BBLPrinterAgent::bambu_filament_id(const std::string &orca_filament_id) {
    auto it = g_bambu_ids.find(orca_filament_id);
    return it == g_bambu_ids.end() ? orca_filament_id : it->second;
}

static std::string utf8(const wxString &s) {
    return std::string(s.ToUTF8().data());
}

static std::string hex_colour(const wxColour &c) {
    char buf[16];
    std::snprintf(buf, sizeof(buf), "#%02x%02x%02x%02x", c.Red(), c.Green(), c.Blue(), c.Alpha());
    return buf;
}

static const char *type_name(Slic3r::FilamentColor::ColorType type) {
    switch (type) {
    case Slic3r::FilamentColor::ColorType::SINGLE_CLR: return "single";
    case Slic3r::FilamentColor::ColorType::MULTI_CLR: return "multi";
    case Slic3r::FilamentColor::ColorType::GRADIENT_CLR: return "gradient";
    }
    return "single";
}

namespace Slic3r::GUI {
#include "probe-swatch.inc"
}

struct SwatchCase {
    std::string name;
    std::vector<std::string> colors;
    int width;
    int height;
    bool force_gradient;
    bool dark;
};

static std::vector<SwatchCase> swatch_cases() {
    std::vector<SwatchCase> cases;
    for (int size : {24, 50}) {
        const std::string suffix = "-" + std::to_string(size);
        cases.push_back({"light" + suffix, {"#fefefeff"}, size, size, false, false});
        cases.push_back({"dark" + suffix, {"#202020ff"}, size, size, false, true});
        cases.push_back({"alpha" + suffix, {"#33669980"}, size, size, false, false});
        cases.push_back({"dual" + suffix, {"#ff0000ff", "#0000ffff"}, size, size, false, false});
        cases.push_back({"dual-alpha" + suffix, {"#ff000080", "#0000ffff"}, size, size, false, false});
        cases.push_back({"triple" + suffix, {"#ff0000ff", "#00ff00ff", "#0000ffff"}, size, size, false, false});
        cases.push_back({"quad" + suffix, {"#000000ff", "#ffffffff", "#ff0000ff", "#00ff00ff"}, size, size, false, false});
        cases.push_back({"gradient-two" + suffix, {"#ff0000ff", "#0000ffff"}, size, size, true, false});
        cases.push_back({"gradient-five" + suffix, {"#ff0000ff", "#00ff00ff", "#0000ffff", "#ffff00ff", "#ff00ffff"}, size, size, false, false});
    }
    cases.push_back({"gradient-alpha-24", {"#ff000080", "#0000ffff"}, 24, 24, true, false});
    cases.push_back({"alpha-zero-24", {"#12345600"}, 24, 24, false, false});
    cases.push_back({"light-in-dark-24", {"#fefefeff"}, 24, 24, false, true});
    cases.push_back({"dark-in-light-24", {"#202020ff"}, 24, 24, false, false});
    return cases;
}

static json run_swatches() {
    json swatches = json::array();
    for (const SwatchCase &item : swatch_cases()) {
        Slic3r::GUI::wxGetApp().dark = item.dark;
        std::vector<wxColour> colors;
        for (const std::string &hex : item.colors) colors.emplace_back(wxString::FromUTF8(hex));
        wxBitmap bmp = Slic3r::GUI::create_filament_bitmap(colors, wxSize(item.width, item.height), item.force_gradient);
        wxImage img = bmp.ConvertToImage();
        std::string pixels;
        pixels.reserve(static_cast<size_t>(item.width * item.height * 8));
        char buf[16];
        for (int y = 0; y < item.height; ++y) {
            for (int x = 0; x < item.width; ++x) {
                std::snprintf(buf, sizeof(buf), "%02x%02x%02x", img.GetRed(x, y), img.GetGreen(x, y), img.GetBlue(x, y));
                pixels += buf;
                pixels += "ff";
            }
        }
        json row = json::object();
        row["name"] = item.name;
        row["width"] = item.width;
        row["height"] = item.height;
        row["forceGradient"] = item.force_gradient;
        row["dark"] = item.dark;
        row["colors"] = item.colors;
        row["pixels"] = std::move(pixels);
        swatches.push_back(std::move(row));
    }
    json out = json::object();
    out["swatches"] = std::move(swatches);
    return out;
}

static int probe_main(int argc, char **argv) {
    if (const char *mode = std::getenv("PROBE_MODE"); mode && std::string(mode) == "swatches") {
        std::cout << run_swatches().dump() << "\n";
        return 0;
    }
    if (const char *mode = std::getenv("PROBE_MODE"); mode && std::string(mode) == "html") {
        for (const char *hex : {"#FF6A13FF", "#FF6A1380", "#336699FF", "#FFFFFFFF"}) {
            wxColour c(wxString::FromUTF8(hex));
            std::cout << hex << " -> " << utf8(c.GetAsString(wxC2S_HTML_SYNTAX)) << "\n";
        }
        return 0;
    }
    if (argc < 3) {
        std::cerr << "usage: filament-colour-probe <resources-dir> <codes-json> [ids...]\n";
        return 2;
    }
    g_resources_dir = argv[1];
    const std::string codes_path = argv[2];
    std::vector<std::string> ids;
    if (argc > 3) {
        for (int i = 3; i < argc; ++i) ids.emplace_back(argv[i]);
    } else {
        std::ifstream in(codes_path);
        json doc = json::parse(in);
        for (const auto &item : doc.at("data")) ids.push_back(item.at("fila_id").get<std::string>());
        std::sort(ids.begin(), ids.end());
        ids.erase(std::unique(ids.begin(), ids.end()), ids.end());
    }
    if (const char *bambu = std::getenv("PROBE_BAMBU_IDS_JSON")) {
        std::ifstream in(bambu);
        if (in) {
            json doc = json::parse(in);
            for (const auto &item : doc.at("filaments").items())
                g_bambu_ids.emplace(item.key(), item.value().at("bambu_id").get<std::string>());
        }
    }
    Slic3r::FilamentColorCodeQuery query;
    json out = json::object();
    json result = json::object();
    for (const std::string &id : ids) {
        Slic3r::FilamentColorCodes *codes = query.GetFilaInfoMap(wxString::FromUTF8(id));
        if (!codes) continue;
        json entries = json::array();
        for (const auto &pair : *codes->GetFilamentColor2CodeMap()) {
            const Slic3r::FilamentColor &color = pair.first;
            Slic3r::FilamentColorCode *entry = pair.second;
            json row = json::object();
            row["code"] = utf8(entry->GetFilaColorCode());
            row["filamentType"] = utf8(codes->GetFilaType());
            row["colorType"] = type_name(color.m_color_type);
            json colors = json::array();
            for (const wxColour &c : color.m_colors) colors.push_back(hex_colour(c));
            row["colors"] = std::move(colors);
            std::map<std::string, std::string> sorted_names;
            for (const auto &item : entry->m_fila_color_names)
                sorted_names[utf8(item.first)] = utf8(item.second);
            json names = json::object();
            for (const auto &[language, name] : sorted_names) names[language] = name;
            row["names"] = std::move(names);
            entries.push_back(std::move(row));
        }
        result[id] = std::move(entries);
    }
    out["ids"] = std::move(result);
    std::cout << out.dump(2) << "\n";
    return 0;
}

class ColourProbeWxApp : public wxApp {};
wxIMPLEMENT_APP_NO_MAIN(ColourProbeWxApp);

int main(int argc, char **argv) {
    if (!wxEntryStart(argc, argv)) return 3;
    if (!wxTheApp->CallOnInit()) return 4;
    const int rc = probe_main(argc, argv);
    wxTheApp->OnExit();
    wxEntryCleanup();
    return rc;
}
