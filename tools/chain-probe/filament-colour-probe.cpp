// Oracle for `EncodedFilament.cpp`'s FilamentColorCodeQuery over the pinned
// 2.5.5 checkout. Compiles the original source with stubbed app/config hooks;
// prints the per-id colour maps in FilamentColor2CodeMap order.
#include "EncodedFilament.hpp"
#include "GUI_App.hpp"
#include "libslic3r/Utils.hpp"
#include "slic3r/Utils/BBLPrinterAgent.hpp"
#include <wx/string.h>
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

int main(int argc, char **argv) {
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
